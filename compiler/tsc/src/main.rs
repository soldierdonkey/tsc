//! The `tsc` command. `tsc run <project>` and `tsc test <project>` come
//! with the interpreter; `tsc build` comes with the compiler.

use std::process::ExitCode;

const USAGE: &str = "usage: tsc run <project>\n       tsc test <project> [<path>...]";

fn main() -> ExitCode {
    eprintln!("tsc: nothing is implemented yet\n{USAGE}");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    #[test]
    fn usage_names_both_commands() {
        assert!(super::USAGE.contains("tsc run"));
        assert!(super::USAGE.contains("tsc test"));
    }
}
