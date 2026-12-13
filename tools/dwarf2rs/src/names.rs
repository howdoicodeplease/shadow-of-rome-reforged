//! Turning C/C++ names into valid, unique Rust identifiers.

use std::collections::BTreeSet;

/// Strict and reserved Rust keywords (2021 edition, plus `gen` and `try`).
const KEYWORDS: &[&str] = &[
    "Self", "abstract", "as", "async", "await", "become", "box", "break", "const", "continue",
    "crate", "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if",
    "impl", "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub",
    "ref", "return", "self", "static", "struct", "super", "trait", "true", "try", "type", "typeof",
    "union", "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// Type-namespace names the generated code itself relies on. A guest type
/// with one of these names would shadow them.
const RESERVED_TYPE_NAMES: &[&str] = &[
    "Ps2F32", "bool", "char", "core", "f32", "f64", "i128", "i16", "i32", "i64", "i8", "isize",
    "sor_ps2", "std", "str", "u128", "u16", "u32", "u64", "u8", "usize",
];

pub fn is_keyword(name: &str) -> bool {
    KEYWORDS.binary_search(&name).is_ok()
}

/// Maps an arbitrary C++ name onto `[A-Za-z0-9_]+`.
///
/// Identifier characters are kept. `*`, `&` and `~` become the words `ptr`,
/// `ref` and `dtor`. Everything else (`::`, template brackets, commas,
/// spaces, ...) becomes a single `_` separator; separators at the start or
/// end are dropped. Compiler-made names (`@class`, `@anon3`) are given an
/// `anon` prefix. The result never starts with a digit and is never empty.
fn sanitize_chars(raw: &str) -> String {
    let (raw, anonymous) = match raw.strip_prefix('@') {
        Some(rest) => (rest, true),
        None => (raw, false),
    };
    let mut out = String::with_capacity(raw.len() + 5);
    let mut pending_separator = false;
    if anonymous && !raw.starts_with("anon") {
        out.push_str("anon");
        pending_separator = true;
    }
    let push_word = |out: &mut String, pending: &mut bool, word: &str| {
        if *pending && !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
        *pending = false;
        out.push_str(word);
    };
    let mut buf = [0u8; 4];
    for c in raw.chars() {
        match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '_' => {
                push_word(&mut out, &mut pending_separator, c.encode_utf8(&mut buf));
            }
            '*' | '&' | '~' => {
                let word = match c {
                    '*' => "ptr",
                    '&' => "ref",
                    _ => "dtor",
                };
                pending_separator = true;
                push_word(&mut out, &mut pending_separator, word);
                pending_separator = true;
            }
            _ => pending_separator = true,
        }
    }
    if out.is_empty() {
        out.push_str("anon");
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

/// Sanitizes a struct, class, union or enum name.
pub fn sanitize_type_name(raw: &str) -> String {
    let mut name = sanitize_chars(raw);
    if name == "_" {
        name.push_str("anon");
    }
    if is_keyword(&name)
        || RESERVED_TYPE_NAMES.binary_search(&name.as_str()).is_ok()
        || is_generated_module_name(&name)
    {
        name.push('_');
    }
    name
}

/// Sanitizes a member or enumerator name.
pub fn sanitize_field_name(raw: &str) -> String {
    let mut name = sanitize_chars(raw);
    if name == "_" {
        name.push_str("unnamed");
    }
    if is_keyword(&name) {
        name.push('_');
    }
    name
}

/// The name for variant `index` (1-based) of a type whose name has several
/// different layouts.
pub fn conflict_name(base: &str, index: usize) -> String {
    format!("{base}__v{index}")
}

/// The generated module a type lives in, chosen by the first letter of its
/// Rust name. The game prefixes its C++ classes with `class`, so those are
/// spread over `types_class_<letter>` modules by the letter after the
/// prefix instead of all landing in one very large `types_c`.
pub fn module_for(rust_name: &str) -> String {
    let letter = |text: &str| text.chars().find(char::is_ascii_alphanumeric);
    if let Some(c) = rust_name.strip_prefix("class").and_then(letter) {
        if c.is_ascii_alphabetic() {
            return format!("types_class_{}", c.to_ascii_lowercase());
        }
    }
    match letter(rust_name) {
        Some(c) if c.is_ascii_alphabetic() => format!("types_{}", c.to_ascii_lowercase()),
        _ => "types_misc".to_string(),
    }
}

fn is_generated_module_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("types_") else {
        return false;
    };
    let rest = rest.strip_prefix("class_").unwrap_or(rest);
    rest == "misc" || (rest.len() == 1 && rest.chars().all(|c| c.is_ascii_lowercase()))
}

/// Hands out names that are unique within one scope.
#[derive(Default)]
pub struct Uniquifier {
    used: BTreeSet<String>,
}

impl Uniquifier {
    /// Returns `base` if it is free, otherwise `base_2`, `base_3`, ...
    pub fn claim(&mut self, base: &str) -> String {
        if self.used.insert(base.to_string()) {
            return base.to_string();
        }
        let mut n = 2usize;
        loop {
            let candidate = format!("{base}_{n}");
            if self.used.insert(candidate.clone()) {
                return candidate;
            }
            n += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyword_tables_are_sorted_for_binary_search() {
        assert!(KEYWORDS.windows(2).all(|w| w[0] < w[1]));
        assert!(RESERVED_TYPE_NAMES.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn plain_names_are_untouched() {
        assert_eq!(sanitize_type_name("classMODEL_BASE"), "classMODEL_BASE");
        assert_eq!(sanitize_type_name("_JNT_WK"), "_JNT_WK");
        assert_eq!(sanitize_field_name("mSub_rno0"), "mSub_rno0");
        assert_eq!(sanitize_field_name("a__b"), "a__b");
    }

    #[test]
    fn nested_and_template_names() {
        assert_eq!(sanitize_type_name("Outer::Inner"), "Outer_Inner");
        assert_eq!(sanitize_type_name("ns::Vec<int, 4>"), "ns_Vec_int_4");
        assert_eq!(
            sanitize_type_name("Map<Key*, const Value&>"),
            "Map_Key_ptr_const_Value_ref"
        );
        assert_eq!(sanitize_type_name("A<B<C> >::D"), "A_B_C_D");
        assert_eq!(sanitize_type_name("Foo::~Foo"), "Foo_dtor_Foo");
        assert_eq!(sanitize_type_name("operator new[]"), "operator_new");
    }

    #[test]
    fn compiler_generated_names() {
        assert_eq!(sanitize_type_name("@class"), "anon_class");
        assert_eq!(sanitize_type_name("@anon0"), "anon0");
        assert_eq!(sanitize_type_name("@"), "anon");
        assert_eq!(sanitize_type_name(""), "anon");
        assert_eq!(sanitize_type_name("<>"), "anon");
    }

    #[test]
    fn leading_digits_and_non_ascii() {
        assert_eq!(sanitize_type_name("3DVec"), "_3DVec");
        assert_eq!(sanitize_field_name("caf\u{e9}s"), "caf_s");
        assert_eq!(sanitize_field_name("_"), "_unnamed");
    }

    #[test]
    fn keywords_and_reserved_names() {
        assert_eq!(sanitize_field_name("type"), "type_");
        assert_eq!(sanitize_field_name("in"), "in_");
        assert_eq!(sanitize_field_name("loop"), "loop_");
        assert_eq!(sanitize_field_name("self"), "self_");
        assert_eq!(sanitize_field_name("u32"), "u32");
        assert_eq!(sanitize_type_name("u32"), "u32_");
        assert_eq!(sanitize_type_name("Self"), "Self_");
        assert_eq!(sanitize_type_name("struct"), "struct_");
        assert_eq!(sanitize_type_name("Ps2F32"), "Ps2F32_");
        assert_eq!(sanitize_type_name("types_c"), "types_c_");
        assert_eq!(sanitize_type_name("types_misc"), "types_misc_");
        assert_eq!(sanitize_type_name("types_class_a"), "types_class_a_");
        assert_eq!(sanitize_type_name("types_cc"), "types_cc");
    }

    #[test]
    fn uniquifier_suffixes_in_claim_order() {
        let mut names = Uniquifier::default();
        assert_eq!(names.claim("pad"), "pad");
        assert_eq!(names.claim("pad"), "pad_2");
        assert_eq!(names.claim("pad"), "pad_3");
        assert_eq!(names.claim("pad_2"), "pad_2_2");
        assert_eq!(names.claim("other"), "other");
    }

    #[test]
    fn conflict_and_module_names() {
        assert_eq!(conflict_name("anon0", 2), "anon0__v2");
        assert_eq!(module_for("classACTOR"), "types_class_a");
        assert_eq!(module_for("class_2D"), "types_c");
        assert_eq!(module_for("class"), "types_c");
        assert_eq!(module_for("CAMERA_INFO"), "types_c");
        assert_eq!(module_for("_JNT_WK"), "types_j");
        assert_eq!(module_for("QWORD"), "types_q");
        assert_eq!(module_for("_3DVec"), "types_misc");
        assert_eq!(module_for("__"), "types_misc");
    }
}
