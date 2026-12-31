//! Running a program that stops where it is told to.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use nix::sys::ptrace::{self, Options};
use nix::sys::signal::{Signal, kill};
use nix::sys::wait::{WaitPidFlag, WaitStatus, waitpid};
use nix::unistd::Pid;

use super::registers::Registers;

/// The most bytes to read at once, and to tell a value by.
pub(super) const MOST: usize = 1 << 16;
/// The instruction that stops a program.
const STOP: u8 = 0xcc;
/// The event of another program having taken the place of the one before.
const EXEC: i32 = 4;

/// Where a program came to a stop.
pub(super) enum Event {
    /// At one of the addresses to stop at.
    At(u64),
    Ended,
}

/// A program that is run to look at. It is gone when dropped.
pub(super) struct Process {
    pid: Pid,
    memory: File,
    /// How much further than it says each address is.
    moved: u64,
    /// What the instructions to stop at took the place of, by where they are.
    stops: BTreeMap<u64, u8>,
}

impl Process {
    /// Starts the program, which then stands before its first instruction. None where that is not
    /// allowed. `lowest` is the address that it says it starts at.
    pub(super) fn start(program: &str, arguments: &[String], lowest: u64) -> Option<Self> {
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
            memory: memory_of(pid)?,
            moved: 0,
            stops: BTreeMap::new(),
        };
        child.stdin.take()?.write_all(b"\n").ok()?;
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
        let WaitStatus::PtraceEvent(_, _, EXEC) = self.wait()? else {
            return None;
        };
        Some(self.program()? == program)
    }

    fn program(&self) -> Option<PathBuf> {
        std::fs::read_link(format!("/proc/{}/exe", self.pid)).ok()
    }

    /// Where the program starts in memory.
    fn start_address(&self) -> Option<u64> {
        let pid = self.pid;
        let program = self.program()?;
        let program = program.to_str()?;
        let parts = std::fs::read_to_string(format!("/proc/{pid}/maps")).ok()?;
        let first = parts.lines().find(|line| line.ends_with(program))?;
        u64::from_str_radix(first.split('-').next()?, 16).ok()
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

    pub(super) fn registers(&self) -> Option<Registers> {
        Registers::read(self.pid).ok()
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

    /// Lets the program run up to the next stop. None if there is no following it, as when it
    /// starts another thread.
    pub(super) fn go_on(&mut self) -> Option<Event> {
        let mut signal = None;
        loop {
            ptrace::cont(self.pid, signal).ok()?;
            let status = self.wait()?;
            if matches!(status, WaitStatus::Exited(..)) {
                return Some(Event::Ended);
            }
            let WaitStatus::Stopped(_, stopped_by) = status else {
                return None;
            };
            if stopped_by == Signal::SIGTRAP {
                let address = self.registers()?.next().checked_sub(1)?;
                self.back_to(address)?;
                return Some(Event::At(address));
            }
            signal = Some(stopped_by);
        }
    }

    /// Runs the instruction that a stop took the place of.
    pub(super) fn pass(&mut self, address: u64) -> Option<()> {
        let Some(held) = self.stops.get(&address) else {
            return Some(());
        };
        self.memory.write_all_at(&[*held], address).ok()?;
        ptrace::step(self.pid, None).ok()?;
        let WaitStatus::Stopped(_, Signal::SIGTRAP) = self.wait()? else {
            return None;
        };
        self.memory.write_all_at(&[STOP], address).ok()
    }

    fn back_to(&self, address: u64) -> Option<()> {
        self.stops.get(&address)?;
        let mut registers = ptrace::getregs(self.pid).ok()?;
        registers.rip = address;
        ptrace::setregs(self.pid, registers).ok()
    }

    fn wait(&self) -> Option<WaitStatus> {
        waitpid(self.pid, Some(WaitPidFlag::__WALL)).ok()
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // It may have ended by itself.
        _ = kill(self.pid, Signal::SIGKILL);
        while let Some(status) = self.wait() {
            if matches!(status, WaitStatus::Exited(..) | WaitStatus::Signaled(..)) {
                break;
            }
        }
    }
}

fn memory_of(pid: Pid) -> Option<File> {
    let memory = File::options()
        .read(true)
        .write(true)
        .open(format!("/proc/{pid}/mem"));
    memory.ok()
}
