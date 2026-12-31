//! Which functions are no part of what is measured.

use super::entries::Language;

/// Those of the standard libraries, and of landaulet's driver.
const PATHS: [&str; 6] = [
    "core",
    "alloc",
    "std",
    "hashbrown",
    "landaulet",
    "__gnu_cxx",
];

/// What the packages of Go's standard library start with.
const PACKAGES: [&str; 48] = [
    "archive",
    "bufio",
    "bytes",
    "cmp",
    "compress",
    "container",
    "context",
    "crypto",
    "database",
    "debug",
    "embed",
    "encoding",
    "errors",
    "expvar",
    "flag",
    "fmt",
    "go",
    "hash",
    "html",
    "image",
    "index",
    "internal",
    "io",
    "iter",
    "log",
    "maps",
    "math",
    "mime",
    "net",
    "os",
    "path",
    "plugin",
    "reflect",
    "regexp",
    "runtime",
    "slices",
    "sort",
    "strconv",
    "strings",
    "structs",
    "sync",
    "syscall",
    "testing",
    "text",
    "time",
    "type",
    "unicode",
    "vendor",
];
const DRIVER_OF_GO: &str = "github.com/perforate-org/landaulet/go.";

/// Whether a function is one of them, given the names of what it is in and its own.
pub(super) fn is_library(language: Language, path: &[&str]) -> bool {
    let Some(outermost) = path.first() else {
        return true;
    };
    match language {
        // Its functions go by a single name, with the package.
        Language::Go => {
            let package = outermost.split(['/', '.']).next().unwrap_or_default();
            PACKAGES.contains(&package) || outermost.starts_with(DRIVER_OF_GO)
        }
        Language::Rust | Language::C => {
            let is_of_driver = outermost.starts_with("landaulet_") && path.len() == 1;
            PATHS.contains(outermost) || is_of_driver
        }
    }
}
