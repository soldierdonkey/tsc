//! The `tsym` command end to end: `tsym run` and `tsym test` on the six
//! example programs (`examples/`), and on the small projects under
//! `tests/projects/`.

use std::path::{Path, PathBuf};
use std::process::Command;

/// What one run of tsym did.
struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn tsym(args: &[&str]) -> Out {
    let o = Command::new(env!("CARGO_BIN_EXE_tsym"))
        .args(args)
        .output()
        .expect("tsym runs");
    Out {
        code: o.status.code().expect("tsym exits with a code"),
        stdout: String::from_utf8(o.stdout).expect("utf-8 output"),
        stderr: String::from_utf8(o.stderr).expect("utf-8 output"),
    }
}

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

fn project(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/projects")
        .join(name)
}

fn run(dir: &Path) -> Out {
    tsym(&["run", dir.to_str().expect("a utf-8 path")])
}

fn test(dir: &Path, paths: &[&str]) -> Out {
    let mut args = vec!["test", dir.to_str().expect("a utf-8 path")];
    args.extend(paths);
    tsym(&args)
}

/// Each example program's main prints what its doc example states, and
/// every doc example passes.
#[test]
fn the_example_programs() {
    for (name, prints, examples) in [
        (
            "fizzbuzz",
            "1\n2\nFizz\n4\nBuzz\nFizz\n7\n8\nFizz\nBuzz\n11\nFizz\n13\n14\nFizzBuzz\n",
            3,
        ),
        ("summing_a_list", "12\n0\n", 2),
        (
            "shapes",
            "rect with area 6\nsquare with area 16\ndot with area 0\n",
            4,
        ),
        (
            "parsing_with_result",
            "age 42\nerror: too old\nerror: not a number: abc\n",
            4,
        ),
        ("functions_as_values", "10\n24\n4\nabc\n12\n", 4),
        (
            "matrix_transforms",
            "3 4 -> -4 3\n1.0 2.0 4.0 -> 2.0 6.0 2.0\n1.0 2.0 4.0 -> 1.0 2.0\n\
             1 2 3 4 5 -> 3 4 5 1 2\n1 2 3 4 5 -> 2 3 4 5 1\n",
            15,
        ),
    ] {
        let r = run(&example(name));
        assert_eq!((r.code, r.stderr.as_str()), (0, ""), "tsym run {name}");
        assert_eq!(r.stdout, prints, "tsym run {name}");
        let t = test(&example(name), &[]);
        assert_eq!(t.code, 0, "tsym test {name}:\n{}{}", t.stdout, t.stderr);
        assert_eq!(
            t.stdout,
            format!("{examples} passed, 0 failed\n"),
            "tsym test {name}"
        );
    }
}

#[test]
fn a_panic_writes_its_line_and_exits_with_101() {
    // #exit_codes
    let r = run(&project("panic"));
    assert_eq!(r.code, 101);
    assert_eq!(r.stdout, "");
    assert_eq!(r.stderr, "src/main.tsc:1: panic (explicit): out of fuel\n");
}

#[test]
fn running_out_of_stack_is_a_panic() {
    // #resource_panics: forever never stops calling itself
    let r = run(&project("forever"));
    assert_eq!(r.code, 101);
    assert!(
        r.stderr
            .starts_with("src/main.tsc:1: panic (stack_overflow): "),
        "{}",
        r.stderr
    );
}

#[test]
fn defines_run_in_the_order_of_the_walk() {
    // #define_order_walk
    let r = run(&project("order_bac"));
    assert_eq!((r.code, r.stdout.as_str()), (0, "b\na\nc\n"));
    let r = run(&project("order_bca"));
    assert_eq!((r.code, r.stdout.as_str()), (0, "b\nc\na\n"));
}

#[test]
fn containers_of_a_programs_type_are_compared() {
    // #equality, #ordered_types: by the items' own impls
    let r = run(&project("compare_points"));
    assert_eq!((r.code, r.stderr.as_str()), (0, ""));
    assert_eq!(
        r.stdout,
        "path == same: true\npath == start: false\npath == other: false\n\
         path < same: false\nstart < path: true\npath < other: true\n\
         other < path: false\npairs: true\noptions: false\nboxes: true\n"
    );
    let t = test(&project("compare_points"), &[]);
    assert_eq!((t.code, t.stdout.as_str()), (0, "1 passed, 0 failed\n"));
}

#[test]
fn a_programs_canonical_impl_writes_its_type() {
    // #canonical_and_magic: in a struct and in a list, by debug, canonical,
    // assert_eq and returns:
    let r = run(&project("canonical_ratio"));
    assert_eq!(
        (r.code, r.stdout.as_str()),
        (0, "(main::Ratio num = 2 den = 3)\n")
    );
    assert_eq!(
        r.stderr,
        "(main::Recipe\n    name = \"dough\"\n    parts = (list\n        (main::Ratio num = 1 den = 2)))\n\
         (main::Recipe\n    name = \"dough\"\n    parts = (list\n        (main::Ratio num = 1 den = 4)))\n"
    );
    let t = test(&project("canonical_ratio"), &[]);
    assert_eq!((t.code, t.stdout.as_str()), (0, "2 passed, 0 failed\n"));
}

#[test]
fn a_program_that_does_not_compile_exits_with_1() {
    // #open_compile_exit_code: 1 for now
    let r = run(&project("compile_error"));
    assert_eq!(r.code, 1);
    assert_eq!(r.stdout, "");
    assert!(
        r.stderr
            .starts_with("src/main.tsc:1: error (type_mismatch): "),
        "{}",
        r.stderr
    );
    let r = run(&project("missing"));
    assert_eq!(r.code, 1);
    assert!(
        r.stderr.contains("cannot read the entry module"),
        "{}",
        r.stderr
    );
}

#[test]
fn testing_a_project_with_errors_exits_with_1() {
    // #project_errors_tested, in a project with no examples
    let t = test(&project("compile_error"), &[]);
    assert_eq!((t.code, t.stderr.as_str()), (1, ""));
    let error = "src/main.tsc:1: error (type_mismatch): expected a string for \
                 argument 1 of print, found an i32\n";
    assert_eq!(t.stdout, format!("{error}0 passed, 0 failed\n"));
    // whatever a path names
    let t = test(&project("compile_error"), &["main"]);
    assert_eq!((t.code, t.stderr.as_str()), (1, ""));
    assert_eq!(t.stdout, format!("{error}0 passed, 0 failed\n"));
    // nothing is wrong with this one
    let t = test(&project("order_bac"), &[]);
    assert_eq!((t.code, t.stderr.as_str()), (0, ""));
    assert_eq!(t.stdout, "0 passed, 0 failed\n");
}

#[test]
fn a_failing_example_is_reported_and_exits_with_1() {
    // #failed_example_report, as with double's doc under #example_checking.
    // A panic stops only its own example, and the run goes on (#tsc_test).
    let t = test(&project("failing_example"), &[]);
    assert_eq!(t.code, 1);
    assert_eq!(
        t.stdout,
        "src/main.tsc:5: returns:\n--- left\n+++ right\n-9\n+8\n\
         src/main.tsc:11: the example stopped with a panic no panics: states\n\
         src/main.tsc:11: panic (overflow): the result of - does not fit in a u32\n\
         1 passed, 2 failed\n"
    );
    // the program itself still runs
    let r = run(&project("failing_example"));
    assert_eq!((r.code, r.stdout.as_str()), (0, "8\n"));
}

#[test]
fn paths_choose_the_examples() {
    // #tsc_test, with the layout of its examples
    let dir = project("geometry");
    for (paths, passed) in [
        (&[][..], 7),
        (&["geometry"][..], 6),
        (&["geometry::shapes"][..], 4),
        (&["geometry::shapes::area"][..], 1),
        (&["geometry::shapes::area", "geometry::solids"][..], 3),
        (&["main"][..], 1),
    ] {
        let t = test(&dir, paths);
        assert_eq!(t.code, 0, "{paths:?}: {}{}", t.stdout, t.stderr);
        assert_eq!(
            t.stdout,
            format!("{passed} passed, 0 failed\n"),
            "{paths:?}"
        );
    }
    let t = test(&dir, &["geometry::shapes::volume"]);
    assert_eq!(t.code, 1);
    assert_eq!(t.stdout, "");
    assert_eq!(
        t.stderr,
        "tsym test geometry::shapes::volume: shapes has no volume\n"
    );
    let t = test(&dir, &["geometry::shapes::Square.side"]);
    assert_eq!(t.code, 1);
    assert!(t.stderr.contains("Square.side has no path"), "{}", t.stderr);
}

#[test]
fn usage() {
    for args in [&[][..], &["build"][..], &["run"][..]] {
        let r = tsym(args);
        assert_eq!(r.code, 2, "{args:?}");
        assert!(r.stderr.starts_with("usage: tsym run <project>"), "{args:?}");
    }
    let r = tsym(&["--help"]);
    assert_eq!(r.code, 0);
    assert!(r.stdout.starts_with("usage: "));
}

#[test]
fn version() {
    for flag in ["--version", "-V", "version"] {
        let r = tsym(&[flag]);
        assert_eq!(r.code, 0, "{flag}");
        assert_eq!(r.stdout, format!("tsym {}\n", env!("CARGO_PKG_VERSION")), "{flag}");
    }
}
