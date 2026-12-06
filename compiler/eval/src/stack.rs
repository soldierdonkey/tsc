//! Running out of stack (`#resource_panics`).
//!
//! Rust cannot recover from its own stack overflow, so the evaluator checks
//! before it happens. It runs on a thread with a stack of its own size
//! ([`with_stack`]), and at each call compares the address of a local with
//! one taken when the thread started. Past a margin below the size, the
//! call panics with kind `stack_overflow`. How deeply calls may nest varies
//! with the machine (`#resource_limits_vary`).

use std::cell::Cell;

/// The stack size of the evaluator's thread. Only the part a program uses
/// is ever touched.
pub const STACK_SIZE: usize = 256 << 20;

/// How much stack is kept free below the limit, for the work between two
/// checks.
const MARGIN: usize = 4 << 20;

thread_local! {
    /// The lowest address the stack may reach, or 0 when the thread was not
    /// started by [`with_stack`]. Stacks grow down on every host the
    /// interpreter runs on.
    static LIMIT: Cell<usize> = const { Cell::new(0) };
}

fn here() -> usize {
    let local = 0u8;
    std::hint::black_box(&local) as *const u8 as usize
}

/// Runs `f` on a new thread with a stack of [`STACK_SIZE`], whose depth
/// the evaluator checks, and returns its result. Run a program inside it.
pub fn with_stack<R: Send>(f: impl FnOnce() -> R + Send) -> R {
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .name("tsc-eval".into())
            .stack_size(STACK_SIZE)
            .spawn_scoped(s, || {
                LIMIT.with(|l| l.set(here().saturating_sub(STACK_SIZE - MARGIN)));
                f()
            })
            .expect("the evaluator's thread starts")
            .join()
            .unwrap_or_else(|e| std::panic::resume_unwind(e))
    })
}

/// Whether the stack has reached its limit. Always false on a thread not
/// started by [`with_stack`].
pub fn exhausted() -> bool {
    let limit = LIMIT.with(Cell::get);
    limit != 0 && here() < limit
}
