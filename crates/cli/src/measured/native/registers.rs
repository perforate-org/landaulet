//! What the registers hold, by their numbers in debug information.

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

    pub(super) fn stack(&self) -> u64 {
        let [.., stack, _, _, _, _, _, _, _, _] = self.general;
        stack
    }

    /// The address of the next instruction.
    pub(super) fn next(&self) -> u64 {
        self.next
    }
}
