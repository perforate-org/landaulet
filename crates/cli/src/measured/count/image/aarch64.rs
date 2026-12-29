//! `AArch64` (ARM64) instruction normalization for position-independent code fingerprinting.
//!
//! Every `AArch64` instruction is a fixed 32-bit little-endian word. Only six PC-relative encodings
//! embed distances that move when a binary changes: `B`/`BL`, `B.cond`, `CBZ`/`CBNZ`,
//! `TBZ`/`TBNZ`, `LDR (literal)`, and `ADR`/`ADRP` (often paired with `ADD` or `LDR`).

/// Decoded `AArch64` instruction (or `ADRP` + `ADD`/`LDR` pair) with PC-relative offsets zeroed.
pub(super) struct Decoded {
    pub(super) bytes: Vec<u8>,
    pub(super) targets: Vec<(u64, usize)>,
    pub(super) next: u64,
}

const MASK_IMM26: u32 = 0x03FF_FFFF;
const MASK_IMM19: u32 = 0x0007_FFFF << 5;
const MASK_IMM14: u32 = 0x0000_3FFF << 5;
const MASK_IMM12: u32 = 0x0000_0FFF << 10;
const MASK_ADR: u32 = (0x3 << 29) | MASK_IMM19;

/// Decodes one `AArch64` instruction (or paired `ADRP` + `ADD`/`LDR`) at virtual address `at`.
pub(super) fn step(bytes: &[u8], at: u64, most: usize) -> Option<Decoded> {
    let word = read_word(bytes, 0)?;
    if let Some(decoded) = decode_adr_or_adrp(bytes, word, at, most) {
        return Some(decoded);
    }
    if let Some(decoded) = decode_branch_or_literal(word, at, most) {
        return Some(decoded);
    }
    Some(Decoded {
        bytes: word.to_le_bytes().to_vec(),
        targets: Vec::new(),
        next: at.checked_add(4)?,
    })
}

/// Scans an `AArch64` code section and returns all PC-relative data addresses referenced by `ADR`,
/// `ADRP` pairs, or `LDR (literal)` instructions.
pub(super) fn data_starts(code: &[u8], base: u64, most: usize) -> Vec<u64> {
    let mut starts = Vec::new();
    let mut offset = 0_usize;
    while let Some(slice) = code.get(offset..) {
        if slice.len() < 4 {
            break;
        }
        let Some(at) = u64::try_from(offset).ok().and_then(|o| base.checked_add(o)) else {
            break;
        };
        let Some(word) = read_word(slice, 0) else {
            break;
        };
        if let Some(decoded) = decode_adr_or_adrp(slice, word, at, most) {
            starts.extend(decoded.targets.iter().map(|(addr, _)| *addr));
            offset = offset.saturating_add(decoded.bytes.len());
            continue;
        }
        if is_ldr_literal(word)
            && let Some(decoded) = decode_branch_or_literal(word, at, most)
        {
            starts.extend(decoded.targets.iter().map(|(addr, _)| *addr));
        }
        offset = offset.saturating_add(4);
    }
    starts
}

/// Resolves an `AArch64` PLT stub (`ADRP x16, page` + `LDR x17, [x16, #off]`) to its GOT slot.
pub(super) fn plt_target(bytes: &[u8], at: u64) -> Option<u64> {
    for step_idx in 0..3_usize {
        let off = step_idx.checked_mul(4)?;
        let slice = bytes.get(off..)?;
        let pc = at.checked_add(u64::try_from(off).ok()?)?;
        let word = read_word(slice, 0)?;
        if !is_adrp(word) {
            continue;
        }
        let next = read_word(slice, 4)?;
        let rd = word & 0x1F;
        if let Some((offset, _)) = decode_unsigned_mem(next, rd) {
            return adrp_page(word, pc)?.checked_add(offset);
        }
    }
    None
}

fn decode_adr_or_adrp(bytes: &[u8], word: u32, at: u64, most: usize) -> Option<Decoded> {
    if (word & 0x1F00_0000) != 0x1000_0000 {
        return None;
    }
    let masked = word & !MASK_ADR;
    if !is_adrp(word) {
        let target = at.checked_add_signed(adr_imm21(word))?;
        return Some(Decoded {
            bytes: masked.to_le_bytes().to_vec(),
            targets: vec![(target, most)],
            next: at.checked_add(4)?,
        });
    }
    let page = adrp_page(word, at)?;
    let rd = word & 0x1F;
    if let Some(next_word) = read_word(bytes, 4)
        && let Some((offset, size, next_masked)) = decode_adrp_pair(next_word, rd, most)
    {
        let mut out = Vec::with_capacity(8);
        out.extend_from_slice(&masked.to_le_bytes());
        out.extend_from_slice(&next_masked.to_le_bytes());
        return Some(Decoded {
            bytes: out,
            targets: vec![(page.checked_add(offset)?, size)],
            next: at.checked_add(8)?,
        });
    }
    Some(Decoded {
        bytes: masked.to_le_bytes().to_vec(),
        targets: vec![(page, most)],
        next: at.checked_add(4)?,
    })
}

fn decode_adrp_pair(word: u32, adrp_rd: u32, most: usize) -> Option<(u64, usize, u32)> {
    // 64-bit ADD (immediate, shift = 0): `add Xd, Xn, #imm12`
    if (word & 0xFFC0_0000) == 0x9100_0000 && ((word >> 5) & 0x1F) == adrp_rd {
        let imm12 = u64::from((word >> 10) & 0xFFF);
        return Some((imm12, most, word & !MASK_IMM12));
    }
    let (offset, size) = decode_unsigned_mem(word, adrp_rd)?;
    Some((offset, size, word & !MASK_IMM12))
}

fn decode_unsigned_mem(word: u32, base_reg: u32) -> Option<(u64, usize)> {
    // Load/store register (unsigned immediate): bits [29:27]=111, [25:24]=01.
    if (word & 0x3B00_0000) != 0x3900_0000 || ((word >> 5) & 0x1F) != base_reg {
        return None;
    }
    let size_field = (word >> 30) & 3;
    let is_simd = ((word >> 26) & 1) == 1;
    let opc = (word >> 22) & 3;
    let scale = if is_simd && size_field == 0 && (opc == 2 || opc == 3) {
        4_u32
    } else {
        size_field
    };
    let imm12 = u64::from((word >> 10) & 0xFFF);
    let offset = imm12.checked_shl(scale)?;
    let size = 1_usize.checked_shl(scale)?;
    Some((offset, size))
}

fn decode_branch_or_literal(word: u32, at: u64, most: usize) -> Option<Decoded> {
    let (masked, delta, size) = if (word & 0x7C00_0000) == 0x1400_0000 {
        // B / BL (imm26)
        (
            word & !MASK_IMM26,
            sign_extend(word & MASK_IMM26, 26) << 2,
            most,
        )
    } else if (word & 0xFF00_0010) == 0x5400_0000 || (word & 0x7E00_0000) == 0x3400_0000 {
        // B.cond / CBZ / CBNZ (imm19)
        (
            word & !MASK_IMM19,
            sign_extend((word >> 5) & 0x7_FFFF, 19) << 2,
            most,
        )
    } else if (word & 0x7E00_0000) == 0x3600_0000 {
        // TBZ / TBNZ (imm14)
        (
            word & !MASK_IMM14,
            sign_extend((word >> 5) & 0x3FFF, 14) << 2,
            most,
        )
    } else if is_ldr_literal(word) {
        (
            word & !MASK_IMM19,
            sign_extend((word >> 5) & 0x7_FFFF, 19) << 2,
            ldr_literal_size(word, most),
        )
    } else {
        return None;
    };
    Some(Decoded {
        bytes: masked.to_le_bytes().to_vec(),
        targets: vec![(at.checked_add_signed(delta)?, size)],
        next: at.checked_add(4)?,
    })
}

fn is_adrp(word: u32) -> bool {
    (word & 0x9F00_0000) == 0x9000_0000
}

fn is_ldr_literal(word: u32) -> bool {
    (word & 0x3B00_0000) == 0x1800_0000
}

fn ldr_literal_size(word: u32, most: usize) -> usize {
    let opc = (word >> 30) & 3;
    let is_simd = ((word >> 26) & 1) == 1;
    match (is_simd, opc) {
        (false, 0 | 2) | (true, 0) => 4,
        (_, 1) => 8,
        (true, 2) => 16,
        _ => most,
    }
}

fn adr_imm21(word: u32) -> i64 {
    let immlo = (word >> 29) & 0x3;
    let immhi = (word >> 5) & 0x7_FFFF;
    sign_extend((immhi << 2) | immlo, 21)
}

fn adrp_page(word: u32, pc: u64) -> Option<u64> {
    let page_base = pc & !0xFFF;
    page_base.checked_add_signed(adr_imm21(word) << 12)
}

fn sign_extend(value: u32, bits: u32) -> i64 {
    let shift = 64_u32.saturating_sub(bits);
    i64::from(value).wrapping_shl(shift) >> shift
}

fn read_word(bytes: &[u8], offset: usize) -> Option<u32> {
    let chunk: [u8; 4] = bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?;
    Some(u32::from_le_bytes(chunk))
}

#[cfg(test)]
mod tests {
    use super::{data_starts, plt_target, step};

    #[test]
    fn normalizes_branches_and_literal_loads() {
        // `bl +0x40` at 0x1000 -> target 0x1040, normalized to `bl +0` (0x9400_0000)
        let bl = (0x9400_0000_u32 | 0x10).to_le_bytes();
        let decoded = step(&bl, 0x1000, 1024).unwrap();
        assert_eq!(decoded.bytes, 0x9400_0000_u32.to_le_bytes());
        assert_eq!(decoded.targets, vec![(0x1040, 1024)]);
        assert_eq!(decoded.next, 0x1004);

        // `b.eq -0x8` at 0x2008 -> target 0x2000
        let imm19 = (0x7_FFFE_u32) << 5; // -2 in 19-bit signed
        let beq = (0x5400_0000_u32 | imm19).to_le_bytes();
        let decoded = step(&beq, 0x2008, 1024).unwrap();
        assert_eq!(decoded.bytes, 0x5400_0000_u32.to_le_bytes());
        assert_eq!(decoded.targets, vec![(0x2000, 1024)]);

        // 64-bit `ldr x0, +0x20` at 0x3000 -> target 0x3020, size 8
        let ldr = (0x5800_0000_u32 | (8 << 5)).to_le_bytes();
        let decoded = step(&ldr, 0x3000, 1024).unwrap();
        assert_eq!(decoded.targets, vec![(0x3020, 8)]);
    }

    #[test]
    fn normalizes_adrp_add_and_plt_pairs() {
        // `adrp x0, +2 pages` at 0x1004 -> page 0x3000; `add x0, x0, #0x128` -> 0x3128
        let adrp: u32 = 0x9000_0000 | (2 << 29); // immlo = 2 -> +2 pages
        let add: u32 = 0x9100_0000 | (0x128 << 10); // Rn=x0, Rd=x0, imm12=0x128
        let mut code = Vec::new();
        code.extend_from_slice(&adrp.to_le_bytes());
        code.extend_from_slice(&add.to_le_bytes());
        let decoded = step(&code, 0x1004, 1024).unwrap();
        assert_eq!(decoded.next, 0x100c);
        assert_eq!(decoded.targets, vec![(0x3128, 1024)]);
        assert_eq!(data_starts(&code, 0x1004, 1024), vec![0x3128]);

        // PLT stub: `adrp x16, +1 page` at 0x4000 -> 0x5000; `ldr x17, [x16, #0x40]` (imm12 = 8)
        let plt_adrp: u32 = 0x9000_0010 | (1 << 29); // Rd=x16, +1 page
        let plt_ldr: u32 = 0xF940_0011 | (16 << 5) | (8 << 10); // 64-bit ldr x17, [x16, #64]
        let mut plt = Vec::new();
        plt.extend_from_slice(&plt_adrp.to_le_bytes());
        plt.extend_from_slice(&plt_ldr.to_le_bytes());
        assert_eq!(plt_target(&plt, 0x4000), Some(0x5040));
    }
}
