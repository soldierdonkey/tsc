//! The provisional interpreter: runs a program from the typed IR of
//! `check`, and reads nothing else. It looks up no type while running: the
//! IR gives every type it needs (Types at run time, in
//! compiler/README.md).
//!
//! Provisional: this crate is deleted when the compiler runs the example
//! programs.
//!
//! Run a program inside [`with_stack`], so that running out of stack is a
//! `stack_overflow` panic and not a crash (`#resource_panics`).

pub mod bigint;
mod builtins;
pub mod examples;
pub mod fail;
mod interp;
pub mod layout;
pub mod num;
mod stack;
pub mod text;
pub mod value;

use std::io::Write;

use check::Checked;
use check::resolve::ModuleId;

pub use examples::{ExampleReport, TestReport, test_project};
pub use fail::{Failure, Panic};
pub use interp::Interp;
pub use stack::{STACK_SIZE, with_stack};
pub use value::Value;

/// Runs a checked program (`#main_type`): evaluates every define once, in
/// the order the dependency pass gives (`#define_evaluation_order`,
/// `#define_side_effects`), then calls main. print writes to `out`, and
/// debug to `err` (`#debug`).
///
/// Call it only on a program with no errors, whose entry module defines
/// main, and inside [`with_stack`].
pub fn run(c: &Checked, out: &mut dyn Write, err: &mut dyn Write) -> Result<(), Failure> {
    let program = c
        .program
        .as_ref()
        .expect("run is called on a program with no errors");
    let main = c
        .res
        .define(ModuleId(0), "main")
        .expect("the entry module defines main");
    let inst = program
        .define_fn(main)
        .expect("main is a fn with no type parameters");
    let span = program.instance(inst).def.span;
    let mut interp = Interp::new(program, out, err);
    for &item in &c.order {
        interp.define(item)?;
    }
    interp.call(inst, span)?;
    Ok(())
}
