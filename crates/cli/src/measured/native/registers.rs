//! What the registers hold, by their numbers in debug information.

use iced_x86::Register;
use nix::libc::user_regs_struct;
use nix::sys::ptrace;
use nix::unistd::Pid;

/// Where x86-64 returns numbers, by the DWARF number of the register.
pub(super) const RAX: u16 = 0;
pub(super) const RDX: u16 = 1;
pub(super) const RCX: u16 = 2;
pub(super) const RBX: u16 = 3;
pub(super) const RSI: u16 = 4;
/// Where the caller says where to put a result that fits no register.
pub(super) const RDI: u16 = 5;
pub(super) const R8: u16 = 8;
const R9: u16 = 9;
/// Where Go holds what it knows of the current goroutine.
pub(super) const R14: u16 = 14;
pub(super) const XMM0: u16 = 17;

/// The registers of a program that stands still.
pub(super) struct Registers {
    general: [u64; 16],
    /// The lower half of each vector register.
    vector: [u64; 16],
    next: u64,
}

impl Registers {
    pub(super) fn read(pid: Pid) -> nix::Result<Self> {
        let regs = ptrace::getregs(pid)?;
        let floats = ptrace::getregset::<ptrace::regset::NT_PRFPREG>(pid)?;
        let mut vector = [0; 16];
        for (held, words) in vector.iter_mut().zip(floats.xmm_space.chunks(4)) {
            if let [low, high, ..] = words {
                *held = u64::from(*high) << 32 | u64::from(*low);
            }
        }
        let general = [
            regs.rax, regs.rdx, regs.rcx, regs.rbx, regs.rsi, regs.rdi, regs.rbp, regs.rsp,
            regs.r8, regs.r9, regs.r10, regs.r11, regs.r12, regs.r13, regs.r14, regs.r15,
        ];
        Ok(Self {
            general,
            vector,
            next: regs.rip,
        })
    }

    pub(super) fn get(&self, number: u16) -> Option<u64> {
        let at = usize::from(number);
        let vector = || self.vector.get(at.checked_sub(usize::from(XMM0))?);
        self.general.get(at).or_else(vector).copied()
    }

    /// What a caller puts whole numbers into, those that it does not need for more than that included.
    pub(super) fn given(&self) -> Vec<u64> {
        let each = [RDI, RSI, RDX, RCX, R8, R9].into_iter();
        each.filter_map(|register| self.get(register)).collect()
    }

    pub(super) fn stack(&self) -> u64 {
        let [.., stack, _, _, _, _, _, _, _, _] = self.general;
        stack
    }

    /// The address of the next instruction.
    pub(super) fn next(&self) -> u64 {
        self.next
    }
}

/// What the registers for addresses and whole numbers hold.
pub(super) struct Words(user_regs_struct);

impl Words {
    pub(super) fn read(pid: Pid) -> nix::Result<Self> {
        ptrace::getregs(pid).map(Self)
    }

    /// What a register holds, or a part of one. A segment starts there. None for a vector.
    pub(super) fn get(&self, register: Register) -> Option<u64> {
        let words = &self.0;
        let all = [
            (Register::RAX, words.rax),
            (Register::RBX, words.rbx),
            (Register::RCX, words.rcx),
            (Register::RDX, words.rdx),
            (Register::RSI, words.rsi),
            (Register::RDI, words.rdi),
            (Register::RBP, words.rbp),
            (Register::RSP, words.rsp),
            (Register::R8, words.r8),
            (Register::R9, words.r9),
            (Register::R10, words.r10),
            (Register::R11, words.r11),
            (Register::R12, words.r12),
            (Register::R13, words.r13),
            (Register::R14, words.r14),
            (Register::R15, words.r15),
            (Register::FS, words.fs_base),
            (Register::GS, words.gs_base),
            (Register::CS, 0),
            (Register::DS, 0),
            (Register::ES, 0),
            (Register::SS, 0),
        ];
        let full = register.full_register();
        let (_, whole) = all.into_iter().find(|(it, _)| *it == full)?;
        Some(match register.size() {
            1 => whole & 0xff,
            2 if register.is_gpr16() => whole & 0xffff,
            4 => whole & 0xffff_ffff,
            _ => whole,
        })
    }
}
