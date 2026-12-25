//! The `tsym` command. `tsym run <project>` and `tsym test <project>` come
//! with the interpreter; `tsym build` comes with the compiler.

mod select;

use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use eval::{ExampleReport, Failure, TestReport};
use syntax::{Project, load_project};

const USAGE: &str = "usage: tsym run <project>\n       tsym test <project> [<path>...]\n       tsym --version";

/// The program ran, and main returned (`#exit_codes`).
const OK: u8 = 0;
/// The program does not compile, or `tsym test` found a failing example
/// (`#failed_example_report`) or an error in the project
/// (`#project_errors_tested`).
///
/// Provisional: the spec gives no exit code for a program that does not
/// compile (`#open_compile_exit_code`).
const FAILED: u8 = 1;
/// The command line is not one tsym understands.
///
/// Temporary choice: 2, as many commands do for a usage error.
const MISUSE: u8 = 2;
/// A panic ended the program (`#exit_codes`).
const PANICKED: u8 = 101;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.as_slice() {
        [cmd, project] if cmd == "run" => run(Path::new(project)),
        [cmd, project, paths @ ..] if cmd == "test" => test(Path::new(project), paths),
        [flag] if matches!(flag.as_str(), "help" | "-h" | "--help") => {
            println!("{USAGE}");
            OK
        }
        // The version of the compiler workspace, which release.sh sets.
        [flag] if matches!(flag.as_str(), "version" | "-V" | "--version") => {
            println!("tsym {}", env!("CARGO_PKG_VERSION"));
            OK
        }
        _ => {
            eprintln!("{USAGE}");
            MISUSE
        }
    };
    ExitCode::from(code)
}

fn load(dir: &Path) -> Option<Project> {
    load_project(dir).map_err(|e| eprintln!("tsym: {e}")).ok()
}

/// `tsym run <project>`: checks the program, then runs it (`#main_type`).
/// Both run on the evaluator's thread, where the typed IR stays.
fn run(dir: &Path) -> u8 {
    let Some(project) = load(dir) else {
        return FAILED;
    };
    eval::with_stack(|| {
        let checked = check::check(&project);
        for d in &checked.diagnostics {
            eprintln!("{}", d.render(&project.sources));
        }
        if checked.has_errors() {
            return FAILED;
        }
        let mut out = io::stdout().lock();
        let result = eval::run(&checked, &mut out, &mut io::stderr().lock());
        let _ = out.flush();
        match result {
            Ok(()) => OK,
            Err(f) => {
                eprintln!("{}", f.render(&project.sources));
                match f {
                    Failure::Panic(_) => PANICKED,
                    // Provisional: a feature the interpreter does not run
                    // yet is not a panic of the program; the interpreter
                    // cannot run it, as if it did not compile. Canonical
                    // text is checked only by tsym test.
                    Failure::Unsupported { .. } | Failure::Text { .. } => FAILED,
                }
            }
        }
    })
}

/// `tsym test <project> [<path>...]`: runs every doc example the paths name,
/// or every one in the project (`#tsym_test`). A panic stops only its own
/// example. The project itself is checked too, whatever the paths name
/// (`#project_errors_tested`). The report goes to standard output, and debug
/// to standard error.
fn test(dir: &Path, paths: &[String]) -> u8 {
    let Some(project) = load(dir) else {
        return FAILED;
    };
    let chosen = match select::select(&project, paths) {
        Ok(c) => c,
        Err(errors) => {
            for e in errors {
                eprintln!("{e}");
            }
            return FAILED;
        }
    };
    let report = eval::with_stack(|| {
        let mut err = io::stderr().lock();
        let examples: Vec<ExampleReport> = chosen
            .iter()
            .map(|(m, ex)| eval::examples::test_example(&project, *m, ex, &mut err))
            .collect();
        TestReport::new(&project, examples)
    });
    print!("{}", report.render());
    if report.ok() { OK } else { FAILED }
}

#[cfg(test)]
mod tests {
    #[test]
    fn usage_names_both_commands() {
        assert!(super::USAGE.contains("tsym run"));
        assert!(super::USAGE.contains("tsym test"));
    }
}
