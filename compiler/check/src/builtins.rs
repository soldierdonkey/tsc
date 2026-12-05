//! The built-in names: the built-in types, functions and special forms
//! (`#types`, `#builtins`), which every module sees without a mod form.
//!
//! Name resolution needs only the names and what kind of thing each is.
//! The signatures of the built-in functions are the type pass's table, in
//! `prelude.rs`.
//!
//! Keep in sync with the spec, as the word lists of
//! `tools/vscode-tsc/build-grammar.js` are.

/// What a built-in name is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltinKind {
    /// A type with no variants or fields to name (`#primitive_types`,
    /// `#unit_and_never`, `#list`, `#array`, `#map`, `#box`).
    Type,
    /// A built-in enum and its variants, in order (`#option_and_result`,
    /// `#parse_error`).
    Enum(&'static [&'static str]),
    /// A built-in struct and its fields, in order (`#pair`).
    Struct(&'static [&'static str]),
    /// A function, which can be passed as a value
    /// (`#builtin_functions_are_values`).
    Function,
    /// list and array: called like functions, but never values
    /// (`#list_array_not_values`).
    Variadic,
    /// A special form: called like a function, never a value, and no
    /// binding may take its name (`#builtin_special_forms`,
    /// `#reserved_names`).
    SpecialForm,
    /// A built-in bound (`#lt_and_le`).
    Bound,
}

/// A built-in name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Builtin {
    pub name: &'static str,
    pub kind: BuiltinKind,
}

/// The index of a built-in in [`BUILTINS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BuiltinId(pub u16);

impl BuiltinId {
    pub fn get(self) -> &'static Builtin {
        &BUILTINS[self.0 as usize]
    }

    pub fn name(self) -> &'static str {
        self.get().name
    }

    pub fn kind(self) -> BuiltinKind {
        self.get().kind
    }
}

/// Finds a built-in by name.
pub fn lookup(name: &str) -> Option<BuiltinId> {
    BUILTINS
        .iter()
        .position(|b| b.name == name)
        .map(|i| BuiltinId(i as u16))
}

const fn ty(name: &'static str) -> Builtin {
    Builtin {
        name,
        kind: BuiltinKind::Type,
    }
}

const fn func(name: &'static str) -> Builtin {
    Builtin {
        name,
        kind: BuiltinKind::Function,
    }
}

const fn special(name: &'static str) -> Builtin {
    Builtin {
        name,
        kind: BuiltinKind::SpecialForm,
    }
}

/// Every built-in name.
pub static BUILTINS: &[Builtin] = &[
    // #primitive_types
    ty("u8"),
    ty("u16"),
    ty("u32"),
    ty("u64"),
    ty("u128"),
    ty("u256"),
    ty("ubig"),
    ty("usize"),
    ty("i8"),
    ty("i16"),
    ty("i32"),
    ty("i64"),
    ty("i128"),
    ty("i256"),
    ty("ibig"),
    ty("isize"),
    ty("f32"),
    ty("f64"),
    ty("f128"),
    ty("f256"),
    ty("bool"),
    ty("char"),
    ty("string"),
    // #unit_and_never, #list, #array, #map, #box
    ty("Unit"),
    ty("Never"),
    ty("List"),
    ty("Array"),
    ty("Map"),
    ty("Box"),
    // #option_and_result, #parse_error
    Builtin {
        name: "Option",
        kind: BuiltinKind::Enum(&["Some", "None"]),
    },
    Builtin {
        name: "Result",
        kind: BuiltinKind::Enum(&["Ok", "Error"]),
    },
    Builtin {
        name: "ParseError",
        kind: BuiltinKind::Enum(&["Empty", "Invalid", "OutOfRange"]),
    },
    // #pair
    Builtin {
        name: "Pair",
        kind: BuiltinKind::Struct(&["first", "second"]),
    },
    // #arithmetic, #comparison: the operators
    func("=="),
    func("<="),
    func(">="),
    func("+"),
    func("-"),
    func("*"),
    func("/"),
    func("%"),
    func("<"),
    func(">"),
    // #arithmetic, #comparison
    func("pow"),
    func("powf"),
    func("abs"),
    func("neg"),
    func("zero"),
    func("one"),
    func("min"),
    func("max"),
    func("clamp"),
    // #boolean_logic
    func("not"),
    func("and"),
    func("or"),
    func("xor"),
    // #bitwise
    func("bit_not"),
    func("bit_and"),
    func("bit_or"),
    func("bit_xor"),
    func("shl"),
    func("shr"),
    // #casting, #to_string, #canonical
    func("as"),
    func("try_as"),
    func("wrap"),
    func("parse"),
    func("to_string"),
    func("bineq"),
    func("canonical"),
    // #value_of
    func("value_of"),
    // #list_array_builtins, #box_builtins
    Builtin {
        name: "list",
        kind: BuiltinKind::Variadic,
    },
    Builtin {
        name: "array",
        kind: BuiltinKind::Variadic,
    },
    func("get"),
    func("box"),
    func("unbox"),
    func("fill"),
    func("build"),
    func("to_list"),
    func("to_array"),
    func("head"),
    func("rest"),
    func("append"),
    func("take"),
    func("drop"),
    func("split"),
    func("at"),
    func("set"),
    func("set_at"),
    func("map"),
    func("fold"),
    func("zip"),
    // #builtin_special_forms
    special("print"),
    special("panic"),
    special("assert"),
    special("assert_eq"),
    special("debug"),
    special("canonical_of"),
    // #lt_and_le
    Builtin {
        name: "Lt",
        kind: BuiltinKind::Bound,
    },
    Builtin {
        name: "Le",
        kind: BuiltinKind::Bound,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn names_are_unique() {
        let mut seen = HashSet::new();
        for b in BUILTINS {
            assert!(seen.insert(b.name), "{} is listed twice", b.name);
        }
    }

    #[test]
    fn finds_by_name() {
        assert_eq!(lookup("print").unwrap().kind(), BuiltinKind::SpecialForm);
        assert_eq!(lookup("list").unwrap().kind(), BuiltinKind::Variadic);
        assert!(matches!(
            lookup("Option").unwrap().kind(),
            BuiltinKind::Enum(["Some", "None"])
        ));
        assert_eq!(lookup("nope"), None);
    }
}
