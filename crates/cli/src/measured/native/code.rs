//! What single instructions of a program do.

use iced_x86::{Decoder, DecoderOptions, FlowControl, Instruction, Mnemonic, OpKind, Register};
use object::{Object, ObjectSegment};

use super::process::Process;

/// The longest that an instruction can be.
const LONGEST: u64 = 15;

/// What an instruction does that matters here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// It calls a function.
    Call,
    /// It divides whole numbers, which takes longer for some than for others.
    Division,
}

fn read(bytes: &[u8], address: u64) -> Instruction {
    Decoder::with_ip(64, bytes, address, DecoderOptions::NONE).decode()
}

/// The instruction at an address of a program.
fn at(file: &object::File<'_>, address: u64) -> Option<Instruction> {
    let bytes = file.segments().find_map(|segment| {
        let left = segment.address().checked_add(segment.size())?;
        let left = left.checked_sub(address)?.min(LONGEST);
        segment.data_range(address, left).ok()?
    })?;
    Some(read(bytes, address))
}

/// The number that stands in the instruction at an address, if there is one that something may be
/// compared with.
pub(super) fn constant(file: &object::File<'_>, address: u64) -> Option<u64> {
    let instruction = at(file, address)?;
    let may_compare = matches!(
        instruction.mnemonic(),
        Mnemonic::Cmp | Mnemonic::Sub | Mnemonic::Xor | Mnemonic::Mov
    );
    let last = instruction.op_count().checked_sub(1)?;
    let number = instruction.try_immediate(last).ok()?;
    may_compare.then_some(number)
}

pub(super) fn kind(file: &object::File<'_>, address: u64) -> Option<Kind> {
    let instruction = at(file, address)?;
    match (instruction.mnemonic(), instruction.flow_control()) {
        (Mnemonic::Div | Mnemonic::Idiv, _) => Some(Kind::Division),
        (_, FlowControl::Call | FlowControl::IndirectCall) => Some(Kind::Call),
        _ => None,
    }
}

/// What a division before which the program stands is about to divide, and by what.
pub(super) fn divided(process: &Process, address: u64) -> Option<[u64; 3]> {
    // Its first byte is that of the stop.
    let bytes = process.without_stop(address, LONGEST)?;
    let instruction = read(&bytes, address);
    let words = process.words()?;
    let (size, by) = if instruction.op0_kind() == OpKind::Register {
        let register = instruction.op0_register();
        (register.size(), words.get(register)?)
    } else {
        let size = instruction.memory_size().size();
        let at = instruction.virtual_address(0, 0, |register, _, _| words.get(register))?;
        let bytes = process.read(at, u64::try_from(size).ok()?)?;
        let word = bytes.iter().rev();
        (
            size,
            word.fold(0, |word, byte| word << 8 | u64::from(*byte)),
        )
    };
    let halves = match size {
        8 => [Register::RAX, Register::RDX],
        4 => [Register::EAX, Register::EDX],
        2 => [Register::AX, Register::DX],
        // All of it lies in one.
        _ => [Register::AX, Register::AX],
    };
    let [low, high] = halves.map(|half| words.get(half).unwrap_or_default());
    Some([low, high, by])
}
