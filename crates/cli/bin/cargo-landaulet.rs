//! Entry point for `cargo landaulet`, forwarding to the sibling `landaulet` binary.

use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("landaulet")));
    let program = sibling
        .filter(|path| path.exists())
        .unwrap_or_else(|| "landaulet".into());
    match Command::new(program)
        .args(std::env::args_os().skip(1))
        .status()
    {
        Ok(status) => match status.code().and_then(|code| u8::try_from(code).ok()) {
            Some(code) => ExitCode::from(code),
            None => ExitCode::FAILURE,
        },
        Err(error) => {
            eprintln!("cargo-landaulet: failed to run `landaulet`: {error}");
            ExitCode::from(2)
        }
    }
}
