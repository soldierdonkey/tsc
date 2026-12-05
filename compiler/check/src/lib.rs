//! Name resolution, the dependency pass (`#define_dependencies`), the
//! type pass (`#settled_by_arguments`, `#monomorphization`) and the typed
//! IR that codegen and the evaluator read.
//!
//! Part of the front end shared with the compiler: kept when the
//! interpreter is retired.

pub mod builtins;
pub mod deps;
pub mod resolve;

pub use deps::{Dependencies, Node};
pub use resolve::{ItemId, ModuleId, Res, Resolution, resolve};
