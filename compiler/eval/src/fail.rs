//! How a run fails: a panic (`#exit_codes`), a feature the interpreter does
//! not run yet, or, while examples run, canonical text that fails its check
//! (`#canonical_text_checks`).
//!
//! A panic is a Rust error value, returned up through every call. Rust's
//! own panics are never used for it.

use syntax::diag::category;
use syntax::{Diagnostic, SourceMap, Span};

/// The kinds of panic.
///
/// Provisional: these are the spec's provisional panic categories
/// (`#open_error_categories`), until panics are designed.
pub mod kind {
    /// panic was called (`#panic`).
    pub const EXPLICIT: &str = "explicit";
    /// An assert or assert_eq failed (`#assert`, `#assert_eq`).
    pub const ASSERTION: &str = "assertion";
    /// An index past the end of a list (`#list_index_panics`).
    pub const INDEX: &str = "index";
    /// An integer result that does not fit its type (`#integer_overflow`),
    /// or a shift by its type's width or more (`#shift_width`).
    pub const OVERFLOW: &str = "overflow";
    /// Integer / or % by zero (`#integer_division`).
    pub const DIVISION_BY_ZERO: &str = "division_by_zero";
    /// clamp with its lower bound above its upper one (`#clamp`).
    pub const BAD_BOUNDS: &str = "bad_bounds";
    /// The program ran out of stack (`#resource_panics`).
    pub const STACK_OVERFLOW: &str = "stack_overflow";
    /// The program ran out of memory (`#resource_panics`).
    pub const OUT_OF_MEMORY: &str = "out_of_memory";
    /// Every kind, for the prelude's panic with a kind (`#panic_kind`).
    pub const ALL: [&str; 8] = [
        EXPLICIT,
        ASSERTION,
        INDEX,
        OVERFLOW,
        DIVISION_BY_ZERO,
        BAD_BOUNDS,
        STACK_OVERFLOW,
        OUT_OF_MEMORY,
    ];
}

/// A panic: its kind, its message, and the form that panicked.
#[derive(Clone, Debug, PartialEq)]
pub struct Panic {
    pub kind: &'static str,
    pub message: String,
    pub span: Span,
}

/// Why a run stopped before main returned.
#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    Panic(Panic),
    /// A feature the interpreter does not run yet, such as the big and wide
    /// number types (Big and wide numbers, in compiler/README.md). Not a
    /// panic of the program, so no `panics:` outcome can state it.
    Unsupported {
        what: String,
        span: Span,
    },
    /// While examples run, a Canonical impl returned text that fails its
    /// check (`#canonical_text_checks`): why, and the text. Not a panic, so
    /// no `panics:` outcome can state it.
    Text {
        message: String,
        /// The impl's fn.
        span: Span,
    },
}

impl Failure {
    pub fn panic(kind: &'static str, span: Span, message: impl Into<String>) -> Failure {
        Failure::Panic(Panic {
            kind,
            message: message.into(),
            span,
        })
    }

    pub fn unsupported(span: Span, what: impl Into<String>) -> Failure {
        Failure::Unsupported {
            what: what.into(),
            span,
        }
    }

    pub fn span(&self) -> Span {
        match self {
            Failure::Panic(p) => p.span,
            Failure::Unsupported { span, .. } | Failure::Text { span, .. } => *span,
        }
    }

    /// The panic's kind, if this is a panic.
    pub fn kind(&self) -> Option<&'static str> {
        match self {
            Failure::Panic(p) => Some(p.kind),
            Failure::Unsupported { .. } | Failure::Text { .. } => None,
        }
    }

    /// The line written to standard error: `<file>:<line>: panic (<kind>):
    /// <message>` for a panic (`#exit_codes`).
    ///
    /// Provisional: the line's layout is a placeholder until the wording of
    /// reports is settled (`#open_error_categories`). `<file>` is the path
    /// from the project folder, as in the report of `#tsc_test`. A feature
    /// the interpreter does not run yet uses the same layout, with the
    /// interpreter's own words. Text that fails its check is an error, laid
    /// out as a compile error is.
    pub fn render(&self, sources: &SourceMap) -> String {
        let span = self.span();
        let file = sources.file(span.file);
        let (line, _) = file.line_col(span.start as usize);
        match self {
            Failure::Panic(p) => {
                format!("{}:{line}: panic ({}): {}", file.name, p.kind, p.message)
            }
            Failure::Unsupported { what, .. } => format!(
                "{}:{line}: not supported by the interpreter yet: {what}",
                file.name
            ),
            Failure::Text { message, span } => {
                Diagnostic::error(category::CANONICAL_TEXT, *span, message.as_str()).render(sources)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_the_panic_line() {
        // #exit_codes
        let mut sources = SourceMap::new();
        let file = sources.add(
            "src/main.tsc",
            "(define main = {fn |-> Unit| (panic \"out of fuel\")})",
        );
        let f = Failure::panic(kind::EXPLICIT, Span::new(file, 29, 50), "out of fuel");
        assert_eq!(
            f.render(&sources),
            "src/main.tsc:1: panic (explicit): out of fuel"
        );
    }
}
