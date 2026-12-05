//! Name resolution, the dependency pass (`#define_dependencies`), the
//! type pass (`#settled_by_arguments`, `#monomorphization`) and the typed
//! IR that codegen and the evaluator read.
//!
//! Part of the front end shared with the compiler: kept when the
//! interpreter is retired.

#[cfg(test)]
mod tests {
    #[test]
    fn crate_builds() {}
}
