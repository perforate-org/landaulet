//! Measuring what a revision had, without touching the files at hand.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::Failure;
use crate::measured::cargo::CargoTarget;
use crate::measured::count::{Driver, place};

/// The files of a revision, in a directory that is gone when this is.
pub(crate) struct Checkout {
    repository: PathBuf,
    root: PathBuf,
    /// The directory in it that stands for the current one.
    within: PathBuf,
}

impl Checkout {
    /// Checks out the last commit that the current one and `revision` have in common. What was
    /// added to `revision` later is no change of the one at hand.
    pub(crate) fn since(revision: &str) -> Result<Self, Failure> {
        let here = std::env::current_dir()?;
        let repository = PathBuf::from(git(&here, &["rev-parse", "--show-toplevel"])?);
        let common = git(&here, &["merge-base", "--end-of-options", revision, "HEAD"]);
        let common = common.map_err(|error| {
            format!(
                "nothing is known in common with `{revision}`: a shallow clone needs its history, \
                 as by `git fetch --unshallow`\n{error}"
            )
        })?;
        let prefix = git(&here, &["rev-parse", "--show-prefix"])?;
        // Always the same place, so that what was counted of it is known the next time.
        let root = place(&format!("since {}", repository.display()));
        let root = root.ok_or("there is no home directory to check out files in")?;
        let checkout = Self {
            within: root.join(prefix),
            root,
            repository,
        };
        let at = checkout.root.display().to_string();
        if checkout.root.exists() {
            // One that was stopped left it.
            git(
                &checkout.repository,
                &["worktree", "remove", "--force", &at],
            )?;
        }
        git(
            &checkout.repository,
            &["worktree", "add", "--detach", "--quiet", &at, &common],
        )?;
        Ok(checkout)
    }

    /// Builds a target of it.
    pub(crate) fn build(&self, target: &CargoTarget) -> Result<Driver, Failure> {
        target.build_in(&self.within)
    }
}

impl Drop for Checkout {
    fn drop(&mut self) {
        let at = self.root.display().to_string();
        let removed = git(&self.repository, &["worktree", "remove", "--force", &at]);
        if let Err(error) = removed {
            eprintln!("{at} is left: {error}");
        }
    }
}

/// What git prints.
fn git(within: &Path, arguments: &[&str]) -> Result<String, Failure> {
    let output = Command::new("git")
        .current_dir(within)
        .args(arguments)
        .output()
        .map_err(|error| format!("`git` does not start: {error}"))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        return Err(format!("`git {}` failed: {said}", arguments.join(" ")).into());
    }
    let said = String::from_utf8(output.stdout)?;
    Ok(said.trim_end_matches('\n').to_owned())
}
