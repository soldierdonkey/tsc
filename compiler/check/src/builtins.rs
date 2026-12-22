//! The built-in names: the built-in types, the built-in functions that are
//! not trait methods, and the special forms (`#types`, `#builtins`,
//! `#prelude_contents`), which every module sees without a mod form. The
//! trait methods are the prelude's (`#prelude`), in `std/prelude.tsc`.
//!
//! Also the intrinsic operations: what an impl entry `name = intrinsic`
//! runs (`#intrinsic`). They are not names in scope; each is known by the
//! method it gives, and the evaluator runs it.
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
    /// An intrinsic operation, the body of a prelude method's impl entry
    /// (`#intrinsic`). Not a name in scope.
    Intrinsic,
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

/// Finds a built-in name in scope.
pub fn lookup(name: &str) -> Option<BuiltinId> {
    BUILTINS
        .iter()
        .position(|b| b.name == name && b.kind != BuiltinKind::Intrinsic)
        .map(|i| BuiltinId(i as u16))
}

/// The panic kinds the prelude may give panic (`#panic_kind`). Provisional,
/// as the kinds are (`#open_error_categories`).
pub const PANIC_KINDS: &[&str] = &[
    "explicit",
    "assertion",
    "index",
    "overflow",
    "division_by_zero",
    "bad_bounds",
    "stack_overflow",
    "out_of_memory",
];

/// Finds the intrinsic operation of a prelude method, by the method's name.
pub fn intrinsic(method: &str) -> Option<BuiltinId> {
    BUILTINS
        .iter()
        .position(|b| b.name == method && b.kind == BuiltinKind::Intrinsic)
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

const fn intrinsic_op(name: &'static str) -> Builtin {
    Builtin {
        name,
        kind: BuiltinKind::Intrinsic,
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
    // #boolean_logic
    func("not"),
    func("and"),
    func("or"),
    func("xor"),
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
    func("box"),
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
    func("set_at"),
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
    // #intrinsic: what the prelude's intrinsic entries run, by method
    intrinsic_op("+"),
    intrinsic_op("-"),
    intrinsic_op("*"),
    intrinsic_op("/"),
    intrinsic_op("%"),
    intrinsic_op("pow"),
    intrinsic_op("powf"),
    intrinsic_op("abs"),
    intrinsic_op("neg"),
    intrinsic_op("zero"),
    intrinsic_op("one"),
    intrinsic_op("=="),
    intrinsic_op("<"),
    intrinsic_op("min"),
    intrinsic_op("max"),
    intrinsic_op("clamp"),
    // #panic_kind: panic with kind = ..., which only the prelude may write
    intrinsic_op("panic_kind"),
    intrinsic_op("bineq"),
    intrinsic_op("bit_not"),
    intrinsic_op("bit_and"),
    intrinsic_op("bit_or"),
    intrinsic_op("bit_xor"),
    intrinsic_op("shl"),
    intrinsic_op("shr"),
    intrinsic_op("as"),
    intrinsic_op("try_as"),
    intrinsic_op("wrap"),
    intrinsic_op("parse"),
    intrinsic_op("to_string"),
    intrinsic_op("canonical"),
    intrinsic_op("get"),
    intrinsic_op("len"),
    intrinsic_op("push"),
    intrinsic_op("set"),
    intrinsic_op("map"),
    intrinsic_op("fold"),
    intrinsic_op("zip"),
    intrinsic_op("unbox"),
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
        // a prelude method is not a built-in name; its operation is
        assert_eq!(lookup("+"), None);
        assert_eq!(intrinsic("+").unwrap().kind(), BuiltinKind::Intrinsic);
    }
}
