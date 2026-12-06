//! The five example programs (`examples/`) run, and each main prints what
//! its doc example states.

mod common;

use std::path::{Path, PathBuf};

use syntax::load_project;

fn examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn run_example(name: &str) -> String {
    eval::with_stack(|| {
        let project = load_project(&examples_dir().join(name)).expect(name);
        common::run_project(&project).ok().to_string()
    })
}

#[test]
fn fizzbuzz() {
    assert_eq!(
        run_example("fizzbuzz"),
        "1\n2\nFizz\n4\nBuzz\nFizz\n7\n8\nFizz\nBuzz\n11\nFizz\n13\n14\nFizzBuzz\n"
    );
}

#[test]
fn summing_a_list() {
    assert_eq!(run_example("summing_a_list"), "12\n0\n");
}

#[test]
fn shapes() {
    assert_eq!(
        run_example("shapes"),
        "rect with area 6\nsquare with area 16\ndot with area 0\n"
    );
}

#[test]
fn parsing_with_result() {
    assert_eq!(
        run_example("parsing_with_result"),
        "age 42\nerror: too old\nerror: not a number: abc\n"
    );
}

#[test]
fn functions_as_values() {
    assert_eq!(run_example("functions_as_values"), "10\n24\n4\nabc\n12\n");
}
