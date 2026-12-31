//! A program's machine code, told apart from where it happens to lie.
//!
//! Each change of a program moves what comes after it. The code of a function that did not change
//! then differs in the distances to what it calls and reads. Those are left out, and what is there
//! takes their place: a function by its name, and data by what it holds.

mod aarch64;
mod print;
mod program;

use std::collections::BTreeSet;
use std::fmt::Write;

use serde::{Deserialize, Serialize};

use print::print;
use program::{Program, Target, Thing};

/// The code of a function that a run went through.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Code {
    symbol: String,
    /// Where it lies in the function, each part with its start and its length.
    parts: Vec<(u64, u64)>,
    print: String,
}

/// The code of a program.
pub(super) struct Image(Program);

impl Image {
    /// None if it is no x86-64 or `AArch64` program with the names of its functions.
    pub(super) fn read(bytes: &[u8]) -> Option<Self> {
        Program::read(bytes).map(Self)
    }

    /// The code at the addresses, which are those of instructions of the function.
    pub(super) fn code(&self, symbol: &str, at: &BTreeSet<u64>) -> Option<Code> {
        let holds = |(from, to): &(u64, u64)| at.iter().all(|at| (*from..*to).contains(at));
        let function = self.0.functions(symbol).find(holds)?;
        let mut parts: Vec<(u64, u64)> = Vec::new();
        for at in at {
            let length = self.0.step(*at)?.next.checked_sub(*at)?;
            let from = at.checked_sub(function.0)?;
            match parts.last_mut() {
                Some((last, long)) if last.checked_add(*long) == Some(from) => {
                    *long = long.checked_add(length)?;
                }
                _ => parts.push((from, length)),
            }
        }
        Some(Code {
            symbol: symbol.to_owned(),
            print: print(&self.0, function, &parts)?,
            parts,
        })
    }

    pub(super) fn symbols(&self) -> impl Iterator<Item = &str> {
        self.0.symbols()
    }

    /// The functions that the code of one leads to: those that it calls or jumps to, and those whose
    /// address it takes or finds in data that it reads, as in a table of methods.
    pub(super) fn leads_to(&self, symbol: &str) -> BTreeSet<&str> {
        let mut found = BTreeSet::new();
        for (from, to) in self.0.functions(symbol) {
            let mut next = Some(from);
            while let Some(step) = next.filter(|at| *at < to).and_then(|at| self.0.step(at)) {
                let targets = step.targets.iter();
                found.extend(targets.flat_map(|target| self.functions_at(*target)));
                next = Some(step.next);
            }
        }
        found.remove(symbol);
        found
    }

    /// The function that starts at an address, or those that the data there points to.
    fn functions_at(&self, target: Target) -> Vec<&str> {
        let start = |thing| match thing {
            Some(Thing::Function(name, 0)) => Some(name),
            _ => None,
        };
        match self.0.thing(target) {
            Some(Thing::Data(data)) => {
                let things = data.targets.into_iter().map(|(_, to)| self.0.thing(to));
                things.filter_map(start).collect()
            }
            thing => start(thing).into_iter().collect(),
        }
    }

    /// Whether the program holds the same code, wherever it lies.
    pub(super) fn has(&self, code: &Code) -> bool {
        let functions = self.0.functions(&code.symbol);
        let mut prints = functions.map(|function| print(&self.0, function, &code.parts));
        prints.any(|print| print.as_ref() == Some(&code.print))
    }
}

pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        // Writing to a string does not fail.
        _ = write!(text, "{byte:02x}");
        text
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;
    use std::process::Command;

    use super::{Code, Image};

    /// A program, built with some of its code put in, left out or changed.
    fn image(name: &str, changes: &[&str]) -> Image {
        let source =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("src/measured/count/image/sample.rs");
        let program = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        let mut rustc = Command::new("rustc");
        rustc.args(["--edition=2024", "-Cdebuginfo=0", "-Copt-level=1"]);
        rustc.args(["-Csymbol-mangling-version=v0", "--crate-name=sample"]);
        for change in changes {
            rustc.args(["--cfg", change]);
        }
        let status = rustc.arg("-o").arg(&program).arg(source).status().unwrap();
        assert!(status.success());
        let image = Image::read(&std::fs::read(&program).unwrap()).unwrap();
        std::fs::remove_file(program).unwrap();
        image
    }

    impl Image {
        /// All the code of the function that the symbol names.
        fn whole(&self, symbol: &str) -> Code {
            let (mut next, end) = self.0.functions(symbol).next().unwrap();
            let mut at = BTreeSet::new();
            while next < end {
                at.insert(next);
                next = self.0.step(next).unwrap().next;
            }
            self.code(symbol, &at).unwrap()
        }
    }

    #[test]
    fn only_a_function_that_changed_differs() {
        let before = image("before", &[]);
        let after = image("after", &["moved", "changed"]);
        for name in ["steps", "table", "first", "leads_on", "fills"] {
            let code = before.whole(name);
            assert!(before.has(&code) && after.has(&code), "{name}");
        }
        for name in ["body", "data", "word"] {
            let code = before.whole(name);
            assert!(before.has(&code) && !after.has(&code), "{name}");
        }
    }

    #[test]
    fn the_code_tells_what_it_leads_to() {
        let image = image("leads", &[]);
        assert_eq!(
            image.leads_to("leads_on"),
            BTreeSet::from(["body", "steps"])
        );
        assert!(image.leads_to("table").is_empty());
    }

    #[test]
    fn what_did_not_run_may_change() {
        let before = image("ran", &[]);
        let after = image("ran-changed", &["changed"]);
        let first = BTreeSet::from([before.0.functions("body").next().unwrap().0]);
        assert!(after.has(&before.code("body", &first).unwrap()));
    }

    #[test]
    fn a_program_without_names_is_not_read() {
        assert!(Image::read(b"#!/bin/sh").is_none());
    }

    #[derive(Clone, Copy)]
    struct Sh {
        name: u32,
        kind: u32,
        flags: u64,
        addr: u64,
        off: u64,
        size: u64,
        link: u32,
        entsize: u64,
    }

    fn write_sh(buf: &mut [u8], idx: usize, sh: Sh) {
        let base = 0x180 + idx * 64;
        buf[base..base + 4].copy_from_slice(&sh.name.to_le_bytes());
        buf[base + 4..base + 8].copy_from_slice(&sh.kind.to_le_bytes());
        buf[base + 8..base + 16].copy_from_slice(&sh.flags.to_le_bytes());
        buf[base + 16..base + 24].copy_from_slice(&sh.addr.to_le_bytes());
        buf[base + 24..base + 32].copy_from_slice(&sh.off.to_le_bytes());
        buf[base + 32..base + 40].copy_from_slice(&sh.size.to_le_bytes());
        buf[base + 40..base + 44].copy_from_slice(&sh.link.to_le_bytes());
        buf[base + 56..base + 64].copy_from_slice(&sh.entsize.to_le_bytes());
    }

    /// Builds a minimal 64-bit little-endian `AArch64` ELF with `.text` (`caller` + `callee`) and
    /// `.rodata` (`value`) at configurable virtual addresses.
    fn aarch64_elf(text_vaddr: u64, rodata_vaddr: u64, data_word: u32) -> Vec<u8> {
        let mut elf = vec![0_u8; 0x300];
        // ELF64 header (EM_AARCH64 = 183, ET_DYN = 3)
        elf[0..4].copy_from_slice(b"\x7fELF");
        elf[4] = 2; // ELFCLASS64
        elf[5] = 1; // ELFDATA2LSB
        elf[6] = 1; // EV_CURRENT
        elf[16..18].copy_from_slice(&3_u16.to_le_bytes());
        elf[18..20].copy_from_slice(&183_u16.to_le_bytes());
        elf[20..24].copy_from_slice(&1_u32.to_le_bytes());
        elf[40..48].copy_from_slice(&0x180_u64.to_le_bytes()); // e_shoff
        elf[52..54].copy_from_slice(&64_u16.to_le_bytes()); // e_ehsize
        elf[58..60].copy_from_slice(&64_u16.to_le_bytes()); // e_shentsize
        elf[60..62].copy_from_slice(&5_u16.to_le_bytes()); // e_shnum
        elf[62..64].copy_from_slice(&4_u16.to_le_bytes()); // e_shstrndx

        // `.text` at 0x40 (20 bytes):
        //   caller (16 bytes): `adrp x0, rodata_page`; `add x0, x0, #rodata_off`; `bl callee`; `ret`
        //   callee (4 bytes):  `ret`
        let page_diff = ((rodata_vaddr & !0xFFF).wrapping_sub(text_vaddr & !0xFFF)) >> 12;
        let imm21 = u32::try_from(page_diff & 0x1F_FFFF).unwrap();
        let adrp = 0x9000_0000_u32 | ((imm21 & 3) << 29) | (((imm21 >> 2) & 0x7_FFFF) << 5);
        let rodata_off = u32::try_from(rodata_vaddr & 0xFFF).unwrap();
        let add = 0x9100_0000_u32 | (rodata_off << 10);
        let bl = 0x9400_0000_u32 | 2;
        let ret = 0xD65F_03C0_u32;
        for (idx, word) in [adrp, add, bl, ret, ret].into_iter().enumerate() {
            let at = 0x40 + idx * 4;
            elf[at..at + 4].copy_from_slice(&word.to_le_bytes());
        }
        elf[0x80..0x84].copy_from_slice(&data_word.to_le_bytes());

        let combined = b"\0.text\0.rodata\0.symtab\0.strtab\0caller\0callee\0";
        elf[0x120..0x120 + combined.len()].copy_from_slice(combined);

        let write_sym = |buf: &mut [u8], idx: usize, name: u32, addr: u64, size: u64| {
            let base = 0xC0 + idx * 24;
            buf[base..base + 4].copy_from_slice(&name.to_le_bytes());
            buf[base + 4] = 0x12; // STB_GLOBAL | STT_FUNC
            buf[base + 6..base + 8].copy_from_slice(&1_u16.to_le_bytes());
            buf[base + 8..base + 16].copy_from_slice(&addr.to_le_bytes());
            buf[base + 16..base + 24].copy_from_slice(&size.to_le_bytes());
        };
        write_sym(&mut elf, 1, 31, text_vaddr, 16);
        write_sym(&mut elf, 2, 38, text_vaddr + 16, 4);

        write_sh(
            &mut elf,
            1,
            Sh {
                name: 1,
                kind: 1,
                flags: 6,
                addr: text_vaddr,
                off: 0x40,
                size: 20,
                link: 0,
                entsize: 0,
            },
        );
        write_sh(
            &mut elf,
            2,
            Sh {
                name: 7,
                kind: 1,
                flags: 2,
                addr: rodata_vaddr,
                off: 0x80,
                size: 4,
                link: 0,
                entsize: 0,
            },
        );
        write_sh(
            &mut elf,
            3,
            Sh {
                name: 15,
                kind: 2,
                flags: 0,
                addr: 0,
                off: 0xC0,
                size: 72,
                link: 4,
                entsize: 24,
            },
        );
        write_sh(
            &mut elf,
            4,
            Sh {
                name: 23,
                kind: 3,
                flags: 0,
                addr: 0,
                off: 0x120,
                size: u64::try_from(combined.len()).unwrap(),
                link: 0,
                entsize: 0,
            },
        );
        elf
    }

    #[test]
    fn aarch64_elf_ignores_moves_and_detects_data_changes() {
        let before = Image::read(&aarch64_elf(0x1000, 0x3020, 42)).unwrap();
        let moved = Image::read(&aarch64_elf(0x5000, 0x9080, 42)).unwrap();
        let changed = Image::read(&aarch64_elf(0x5000, 0x9080, 99)).unwrap();

        let code = before.whole("caller");
        assert!(before.has(&code));
        assert!(moved.has(&code));
        assert!(!changed.has(&code));
    }
}
