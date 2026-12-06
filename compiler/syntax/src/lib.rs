//! The lexer, the parser and project loading for TSC (`#lexical`,
//! `#grammar`, `#file_is_module`).
//!
//! Part of the front end shared with the compiler: kept when the
//! interpreter is retired.

pub mod ast;
pub mod diag;
mod docs;
pub mod examples;
pub mod lexer;
pub mod parser;
pub mod prelude;
pub mod project;
pub mod source;
pub mod token;

pub use diag::{Diagnostic, Severity};
pub use project::{LoadError, Project, load_project};
pub use source::{FileId, SourceMap, Span};

/// Lexes and parses one file into a module, attaching its docs.
pub fn parse_module(
    file: FileId,
    path: Vec<String>,
    text: &str,
    diags: &mut Vec<Diagnostic>,
) -> ast::Module {
    let lexed = lexer::lex(file, text, diags);
    let mut items = parser::parse_items(file, text, &lexed.tokens, diags);
    let (doc, lints) = docs::attach(text, &lexed.tokens, lexed.comments, &mut items, diags);
    ast::Module {
        file,
        path,
        doc,
        lints,
        items,
        hidden: Vec::new(),
    }
}
