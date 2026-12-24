//! Diagnostics: errors and warnings, each with a category, a span and a
//! message.

use crate::source::{SourceMap, Span};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

/// The categories a diagnostic may have.
///
/// Provisional (`#open_error_categories`): the spec's own provisional
/// categories are used where one fits. The others are new names, chosen
/// here until errors are designed.
pub mod category {
    /// A character or run of symbols that is not a token, or whitespace
    /// where a joiner forbids it (`#maximal_munch`, `#joiner_spacing`).
    /// Provisional: not in `#open_error_categories`.
    pub const TOKEN: &str = "token";
    /// A malformed literal: a number, char, string or escape
    /// (`#literals`, `#escapes`). Provisional: not in
    /// `#open_error_categories`.
    pub const LITERAL: &str = "literal";
    /// A form that does not have the shape the grammar gives it
    /// (`#grammar`). Provisional: not in `#open_error_categories`.
    pub const SYNTAX: &str = "syntax";
    /// A doc comment or lint command in a place it may not go
    /// (`#doc_documents_nothing`, `#lint_after_doc`,
    /// `#module_lint_commands`). Provisional: not in
    /// `#open_error_categories`.
    pub const DOC: &str = "doc";
    /// A module that cannot be loaded (`#module_path`, `#root_paths`,
    /// `#directory_namespace`), or a mod form that breaks a rule between
    /// modules (`#mod`, `#module_visibility`). Provisional: not in
    /// `#open_error_categories`.
    pub const MODULE: &str = "module";
    /// A name that is not bound, bound twice, reserved or private
    /// (`#bindings_and_scope`, `#reserved_names`, `#private_by_default`,
    /// `#export`). Provisional: not in `#open_error_categories`.
    pub const NAME: &str = "name";
    /// Defines whose values need each other (`#define_dependencies`), or
    /// whose types do (`#annotation_cycles`), and aliases and traits that
    /// reach themselves (`#recursive_alias`, `#supertrait_cycles`).
    /// Provisional: not in `#open_error_categories`.
    pub const CYCLE: &str = "cycle";
    /// A value of the wrong type (`#open_error_categories`).
    pub const TYPE_MISMATCH: &str = "type_mismatch";
    /// A call with the wrong number of arguments, or arguments bound wrongly
    /// (`#open_error_categories`, `#calls`).
    pub const ARITY: &str = "arity";
    /// A variant with no fields written without a call where its value is
    /// meant (`#open_error_categories`, `#uncalled_variant`).
    pub const UNCALLED_VARIANT: &str = "uncalled_variant";
    /// The text a Canonical impl returned fails its check while examples run
    /// (`#open_error_categories`, `#canonical_text_checks`).
    pub const CANONICAL_TEXT: &str = "canonical_text";
    /// A type that is malformed, or a type argument that is missing, extra,
    /// unsettled or of the wrong kind (`#types`, `#type_arguments`,
    /// `#value_arguments`). Provisional: not in `#open_error_categories`.
    pub const TYPE: &str = "type";
    /// A form written in the wrong bracket (`#wrong_bracket`). Provisional:
    /// not in `#open_error_categories`.
    pub const BRACKET: &str = "bracket";
    /// A match that is not exhaustive, or whose arms are malformed
    /// (`#exhaustive_match`, `#ditto`). Provisional: not in
    /// `#open_error_categories`.
    pub const MATCH: &str = "match";
    /// A goal that no impl or bound proves, or a trait or impl that breaks
    /// a rule of traits (`#bounds_proved_at_call`, `#impl_lookup`,
    /// `#traits`). Provisional: not in `#open_error_categories`.
    pub const IMPL: &str = "impl";
}

#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub category: &'static str,
    pub span: Span,
    pub message: String,
}

impl Diagnostic {
    pub fn error(category: &'static str, span: Span, message: impl Into<String>) -> Diagnostic {
        Diagnostic {
            severity: Severity::Error,
            category,
            span,
            message: message.into(),
        }
    }

    pub fn warning(category: &'static str, span: Span, message: impl Into<String>) -> Diagnostic {
        Diagnostic {
            severity: Severity::Warning,
            category,
            span,
            message: message.into(),
        }
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }

    /// The report line: `<file>:<line>: error (<category>): <message>`.
    ///
    /// Provisional: the wording of a report is open
    /// (`#open_error_categories`), so this follows the layout of the panic
    /// line of `#exit_codes`.
    pub fn render(&self, sources: &SourceMap) -> String {
        let file = sources.file(self.span.file);
        let (line, _) = file.line_col(self.span.start as usize);
        format!(
            "{}:{}: {} ({}): {}",
            file.name,
            line,
            self.severity.as_str(),
            self.category,
            self.message
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_like_the_panic_line() {
        let mut sources = SourceMap::new();
        let file = sources.add("src/main.tsc", "(define x = 1)\n(define y = ?)\n");
        let d = Diagnostic::error(category::TOKEN, Span::new(file, 27, 28), "? is not a token");
        assert_eq!(
            d.render(&sources),
            "src/main.tsc:2: error (token): ? is not a token"
        );
    }
}
