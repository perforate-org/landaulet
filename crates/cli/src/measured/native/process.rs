//! Running a program that stops where it is told to.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::ops::Range;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use nix::sys::personality::{self, Persona};
use nix::sys::ptrace::{self, Options};
use nix::sys::signal::{Signal, kill};
use nix::sys::wait::{WaitPidFlag, WaitStatus, waitpid};
use nix::unistd::Pid;

use super::registers::{Registers, Words};

/// The most bytes to read at once, and to tell a value by.
pub(super) const MOST: usize = 1 << 16;
/// The instruction that stops a program.
const STOP: u8 = 0xcc;
/// The events of another program having taken the place of the one before, of a new thread, and
/// of a thread that stands still for no signal.
const EXEC: i32 = 4;
const THREAD: i32 = 3;
const STAND: i32 = 128;

/// Where a program came to a stop.
pub(super) enum Event {
    /// At one of the addresses to stop at.
    At(u64),
    Ended,
}

/// A program that is run to look at. It is gone when dropped.
///
/// All of it has to be done from one thread.
pub(super) struct Process {
    pid: Pid,
    /// The thread that came to a stop.
    thread: Pid,
    /// What to tell it when it goes on.
    signal: Option<Signal>,
    memory: File,
    /// How much further than it says each address is.
    moved: u64,
    /// What the instructions to stop at took the place of, by where they are.
    stops: BTreeMap<u64, u8>,
}

impl Process {
    /// Starts the program, which then stands before its first instruction. None where that is not
    /// allowed. `lowest` is the address that it says it starts at, and `input` what it can read.
    pub(super) fn start(
        program: &str,
        arguments: &[String],
        lowest: u64,
        input: &str,
    ) -> Option<Self> {
        let _in_place = InPlace::new();
        // A shell that waits to be let go, so as to be watched before the program starts.
        let mut child = Command::new("sh")
            .args(["-c", "read -r _ && exec \"$0\" \"$@\"", program])
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let pid = Pid::from_raw(i32::try_from(child.id()).ok()?);
        let options = Options::PTRACE_O_EXITKILL
            | Options::PTRACE_O_TRACEEXEC
            | Options::PTRACE_O_TRACECLONE
            | Options::PTRACE_O_TRACEFORK
            | Options::PTRACE_O_TRACEVFORK;
        if ptrace::seize(pid, options).is_err() {
            _ = child.kill();
            _ = child.wait();
            return None;
        }
        let mut process = Self {
            pid,
            thread: pid,
            signal: None,
            memory: memory_of(pid)?,
            moved: 0,
            stops: BTreeMap::new(),
        };
        let mut read = child.stdin.take()?;
        let input = format!("\n{input}");
        // It may be more than what is taken before the program goes on. If it ends first, nobody
        // needs the rest.
        std::thread::spawn(move || read.write_all(input.as_bytes()));
        let program = std::fs::canonicalize(program).ok()?;
        // The shell itself may also be still to come.
        while !process.is_at_start_of(&program)? {
            ptrace::cont(pid, None).ok()?;
        }
        // Another program lies in the memory now.
        process.memory = memory_of(pid)?;
        process.moved = process.start_address()?.checked_sub(lowest)?;
        Some(process)
    }

    /// Waits for another program to take the place of the one before, and says whether it is this.
    fn is_at_start_of(&self, program: &Path) -> Option<bool> {
        let WaitStatus::PtraceEvent(_, _, EXEC) = wait(self.pid)? else {
            return None;
        };
        Some(self.program()? == program)
    }

    fn program(&self) -> Option<PathBuf> {
        std::fs::read_link(format!("/proc/{}/exe", self.pid)).ok()
    }

    /// Where the program starts in memory.
    fn start_address(&self) -> Option<u64> {
        let pid = u32::try_from(self.pid.as_raw()).ok()?;
        start_of(pid, &self.program()?)
    }

    /// What it holds at an address. None if that is not its own, or too much.
    pub(super) fn read(&self, at: u64, size: u64) -> Option<Vec<u8>> {
        let size = usize::try_from(size).ok().filter(|size| *size <= MOST)?;
        let mut bytes = vec![0; size];
        if size > 0 {
            self.memory.read_exact_at(&mut bytes, at).ok()?;
        }
        Some(bytes)
    }

    pub(super) fn word(&self, at: u64) -> Option<u64> {
        let bytes = self.read(at, 8)?;
        Some(u64::from_le_bytes(bytes.try_into().ok()?))
    }

    /// Where the first part of its memory lies that has such a name.
    pub(super) fn mapped(&self, is_named: impl Fn(&str) -> bool) -> Option<Range<u64>> {
        let parts = std::fs::read_to_string(format!("/proc/{}/maps", self.pid)).ok()?;
        let is_it = |line: &&str| line.split_whitespace().nth(5).is_some_and(&is_named);
        let (start, end) = parts.lines().find(is_it)?.split_once('-')?;
        let end = end.split(' ').next()?;
        let number = |digits| u64::from_str_radix(digits, 16).ok();
        Some(number(start)?..number(end)?)
    }

    pub(super) fn registers(&self) -> Option<Registers> {
        Registers::read(self.thread).ok()
    }

    /// Writes into its memory.
    pub(super) fn write(&self, at: u64, bytes: &[u8]) -> Option<()> {
        self.memory.write_all_at(bytes, at).ok()
    }

    /// What it holds at an address where it was told to stop, as it was before that.
    pub(super) fn without_stop(&self, at: u64, size: u64) -> Option<Vec<u8>> {
        let mut bytes = (1..=size).rev().find_map(|size| self.read(at, size))?;
        *bytes.first_mut()? = *self.stops.get(&at)?;
        Some(bytes)
    }

    pub(super) fn words(&self) -> Option<Words> {
        Words::read(self.thread).ok()
    }

    /// Has the program stop at the address, one that it says itself.
    pub(super) fn stop_at_own(&mut self, address: u64) -> Option<()> {
        self.stop_at(address.checked_add(self.moved)?)
    }

    /// Has the program stop at the address, where that is in memory.
    pub(super) fn stop_at(&mut self, address: u64) -> Option<()> {
        if self.stops.contains_key(&address) {
            return Some(());
        }
        let held = *self.read(address, 1)?.first()?;
        self.memory.write_all_at(&[STOP], address).ok()?;
        self.stops.insert(address, held);
        Some(())
    }

    pub(super) fn stop_no_more_at_own(&mut self, address: u64) -> Option<()> {
        let address = address.checked_add(self.moved)?;
        let held = self.stops.remove(&address)?;
        self.memory.write_all_at(&[held], address).ok()
    }

    /// The address that the program says for one in memory.
    pub(super) fn own(&self, address: u64) -> u64 {
        address.wrapping_sub(self.moved)
    }

    /// The thread that came to a stop, by a number.
    pub(super) fn thread(&self) -> u64 {
        u64::from(self.thread.as_raw().unsigned_abs())
    }

    /// Lets the program run up to the next stop. None if there is no following it, as when it
    /// starts another program.
    pub(super) fn go_on(&mut self) -> Option<Event> {
        loop {
            ptrace::cont(self.thread, self.signal.take()).ok()?;
            let status = self.next()?;
            if let WaitStatus::Stopped(_, stopped_by) = status {
                if stopped_by != Signal::SIGTRAP {
                    self.signal = Some(stopped_by);
                    continue;
                }
                let address = self.registers()?.next().checked_sub(1)?;
                self.back_to(address)?;
                return Some(Event::At(address));
            }
            if matches!(status, WaitStatus::Exited(..)) {
                return Some(Event::Ended);
            }
            if !matches!(status, WaitStatus::PtraceEvent(_, _, THREAD | STAND)) {
                return None;
            }
        }
    }

    /// What the next thread stops for, or the whole program when it ends.
    fn next(&mut self) -> Option<WaitStatus> {
        loop {
            let status = wait_for_any()?;
            let thread = status.pid()?;
            // Another thread that ends takes nothing with it.
            let is_gone = matches!(status, WaitStatus::Exited(..)) && thread != self.pid;
            if !is_gone {
                self.thread = thread;
                return Some(status);
            }
        }
    }

    /// Runs the instruction that a stop took the place of.
    pub(super) fn pass(&mut self, address: u64) -> Option<()> {
        let Some(held) = self.stops.get(&address) else {
            return Some(());
        };
        self.memory.write_all_at(&[*held], address).ok()?;
        loop {
            ptrace::step(self.thread, None).ok()?;
            let WaitStatus::Stopped(_, stopped_by) = wait(self.thread)? else {
                return None;
            };
            if stopped_by == Signal::SIGTRAP {
                break;
            }
            // It came before the instruction ran.
            self.signal = Some(stopped_by);
        }
        self.memory.write_all_at(&[STOP], address).ok()
    }

    fn back_to(&self, address: u64) -> Option<()> {
        self.stops.get(&address)?;
        let mut registers = ptrace::getregs(self.thread).ok()?;
        registers.rip = address;
        ptrace::setregs(self.thread, registers).ok()
    }
}

/// While there is one, programs started from this thread lie at the same addresses each time, where
/// that is allowed.
struct InPlace(Option<Persona>);

impl InPlace {
    fn new() -> Self {
        let before = personality::get().ok();
        let set = |before: &Persona| personality::set(*before | Persona::ADDR_NO_RANDOMIZE).is_ok();
        Self(before.filter(set))
    }
}

impl Drop for InPlace {
    fn drop(&mut self) {
        if let Some(before) = self.0 {
            // At worst, more programs lie at the same addresses.
            _ = personality::set(before);
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // It may have ended by itself.
        _ = kill(self.pid, Signal::SIGKILL);
        // The program is gone only once all its threads are.
        while let Some(status) = wait_for_any() {
            let is_end = matches!(status, WaitStatus::Exited(..) | WaitStatus::Signaled(..));
            if is_end && status.pid() == Some(self.pid) {
                break;
            }
        }
    }
}

/// Where a program starts in the memory of a process.
pub(crate) fn start_of(process: u32, program: &Path) -> Option<u64> {
    let program = program.to_str()?;
    let parts = std::fs::read_to_string(format!("/proc/{process}/maps")).ok()?;
    let first = parts.lines().find(|line| line.ends_with(program))?;
    u64::from_str_radix(first.split('-').next()?, 16).ok()
}

fn wait(pid: Pid) -> Option<WaitStatus> {
    waitpid(pid, Some(WaitPidFlag::__WALL)).ok()
}

/// Waits for any thread of the programs that this thread of ours watches.
fn wait_for_any() -> Option<WaitStatus> {
    waitpid(None, Some(WaitPidFlag::__WALL | WaitPidFlag::__WNOTHREAD)).ok()
}

fn memory_of(pid: Pid) -> Option<File> {
    let memory = File::options()
        .read(true)
        .write(true)
        .open(format!("/proc/{pid}/mem"));
    memory.ok()
}
