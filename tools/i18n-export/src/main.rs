//! Fluent to Android string resources and an iOS String Catalog (research R10).
//!
//! ```text
//! cargo run -p i18n-export            # write the three strings.xml files and the String Catalog
//! cargo run -p i18n-export -- --check # fail when any committed output is out of date (CI)
//! ```
//!
//! `locales/ar.ftl` -> `android/app/src/main/res/values-ar/strings.xml`,
//! `fr.ftl` -> `values-fr`, `en.ftl` -> `values` (the default resources); all three also feed
//! `ios/Manbitna/Resources/Localizable.xcstrings` (source language `ar`).
//!
//! Android mapping:
//! - message id `a-b-c` -> resource name `a_b_c`;
//! - `{ $name }` -> positional `%N$s` (`%N$d` for `$count`), N by first appearance, the selector
//!   first;
//! - a top-level select on `$count` -> `<plurals>` with one `<item>` per category;
//! - a top-level select on `$gender` -> one `<string>` per variant, key suffixed `_female` /
//!   `_male`.
//!
//! iOS mapping (same parsed resources, same lint):
//! - the key is the Fluent message id unchanged (`a-b-c`);
//! - `{ $name }` -> positional `%N$@` (`%N$lld` for `$count`), N numbered as on Android;
//! - a top-level select on `$count` -> plural `variations` per language, with exactly the
//!   categories that language's Fluent message defines. Xcode rejects a plural variation that never
//!   references the number ("Plural variation requires referencing the number in the string"), and
//!   Arabic `zero`/`one`/`two` and French/English `one` often omit it. When none of a language's
//!   variants contains `%1$lld`, that language's value is emitted as a `substitutions` block
//!   instead (`"%#@count@"` whose `count` substitution has `argNum` 1, `lld` and the same plural
//!   variations): the standard String Catalog construct, which compiles to a `.stringsdict` entry
//!   `%1$#@count@` and renders each variant's text exactly as Fluent defines it;
//! - a top-level select on `$gender` -> one key per variant, suffixed `-female` / `-male`.
//!
//! The lint fails (exit code 1) on anything Android cannot express: terms, attributes, message
//! and term references, functions, number literals, nested or non-top-level selects, selectors
//! other than `$count` and `$gender`, numeric variant keys, plural categories outside the CLDR
//! six, a missing `other` or default variant, a literal `%`, and ids that differ from the
//! Arabic source or variable sets that differ between languages.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use fluent_syntax::ast::{Entry, Expression, InlineExpression, Message, Pattern, PatternElement, VariantKey};

const CATEGORIES: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

/// Languages in export order: (locale file stem, Android resource directory).
const TARGETS: [(&str, &str); 3] = [("ar", "values-ar"), ("fr", "values-fr"), ("en", "values")];

const IOS_CATALOG: &str = "ios/Manbitna/Resources/Localizable.xcstrings";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Android,
    Ios,
}

#[derive(Debug, PartialEq, Eq)]
enum Resource {
    String { name: String, value: String },
    Plurals { name: String, items: Vec<(String, String)> },
}

#[derive(Debug)]
struct Exported {
    resources: Vec<Resource>,
    /// The same messages formatted for the String Catalog (keys are the Fluent ids).
    ios: Vec<Resource>,
    /// message id -> sorted variable names, for cross-language checks
    variables: BTreeMap<String, Vec<String>>,
}

fn is_unsupported_text(s: &str) -> bool {
    s.contains('%')
}

fn android_escape(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        match c {
            '\'' => out.push_str("\\'"),
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '@' | '?' if i == 0 => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out
}

struct Ctx<'a> {
    id: &'a str,
    target: Target,
    errors: &'a mut Vec<String>,
    /// variable names by first appearance (selector first)
    order: Vec<String>,
}

impl Ctx<'_> {
    fn err(&mut self, msg: impl std::fmt::Display) {
        let id = self.id;
        self.errors.push(format!("{id}: {msg}"));
    }

    fn escape(&self, s: &str) -> String {
        match self.target {
            Target::Android => android_escape(s),
            Target::Ios => s.to_string(),
        }
    }

    fn index(&mut self, var: &str) -> usize {
        if let Some(p) = self.order.iter().position(|v| v == var) {
            p + 1
        } else {
            self.order.push(var.to_string());
            self.order.len()
        }
    }

    /// Render a pattern containing only text, string literals and variables.
    fn simple(&mut self, p: &Pattern<&str>) -> String {
        let mut out = String::new();
        for el in &p.elements {
            match el {
                PatternElement::TextElement { value } => {
                    if is_unsupported_text(value) {
                        self.err("a literal `%` cannot be expressed; write the word instead");
                    }
                    out.push_str(&self.escape(value));
                }
                PatternElement::Placeable { expression } => match expression {
                    Expression::Inline(InlineExpression::VariableReference { id }) => {
                        let n = self.index(id.name);
                        let kind = match (self.target, id.name == "count") {
                            (Target::Android, true) => "d",
                            (Target::Android, false) => "s",
                            (Target::Ios, true) => "lld",
                            (Target::Ios, false) => "@",
                        };
                        let _ = write!(out, "%{n}${kind}");
                    }
                    Expression::Inline(InlineExpression::StringLiteral { value }) => {
                        out.push_str(&self.escape(value));
                    }
                    Expression::Inline(InlineExpression::MessageReference { .. }) => {
                        self.err("message references are not supported");
                    }
                    Expression::Inline(InlineExpression::TermReference { .. }) => {
                        self.err("terms are not supported");
                    }
                    Expression::Inline(InlineExpression::FunctionReference { .. }) => {
                        self.err("functions (NUMBER, DATETIME, ...) are not supported");
                    }
                    Expression::Inline(InlineExpression::NumberLiteral { .. }) => {
                        self.err("number literals are not supported");
                    }
                    Expression::Inline(InlineExpression::Placeable { .. }) => {
                        self.err("nested placeables are not supported");
                    }
                    Expression::Select { .. } => {
                        self.err("select expressions are only supported as the whole message value");
                    }
                },
            }
        }
        out
    }
}

fn convert_message(m: &Message<&str>, target: Target, errors: &mut Vec<String>) -> (Vec<Resource>, Vec<String>) {
    let id = m.id.name;
    let (name, separator) = match target {
        Target::Android => (id.replace('-', "_"), '_'),
        Target::Ios => (id.to_string(), '-'),
    };
    let mut ctx = Ctx { id, target, errors, order: Vec::new() };
    if !m.attributes.is_empty() {
        ctx.err("attributes are not supported");
    }
    let Some(pattern) = &m.value else {
        ctx.err("a message without a value is not supported");
        return (Vec::new(), Vec::new());
    };

    // A single top-level select?
    let select = match pattern.elements.as_slice() {
        [PatternElement::Placeable { expression: Expression::Select { selector, variants } }] => Some((selector, variants)),
        _ => None,
    };

    let Some((selector, variants)) = select else {
        let value = ctx.simple(pattern);
        let mut vars = ctx.order.clone();
        vars.sort();
        return (vec![Resource::String { name, value }], vars);
    };

    let selector_name = match selector {
        InlineExpression::VariableReference { id } => id.name.to_string(),
        _ => {
            ctx.err("a select must test a variable");
            return (Vec::new(), Vec::new());
        }
    };
    ctx.index(&selector_name);

    let mut keyed: Vec<(String, String, bool)> = Vec::new();
    for v in variants {
        let key = match &v.key {
            VariantKey::Identifier { name } => name.to_string(),
            VariantKey::NumberLiteral { value } => {
                ctx.err(format!("numeric variant key [{value}] is not supported; use plural categories"));
                continue;
            }
        };
        let text = ctx.simple(&v.value);
        keyed.push((key, text, v.default));
    }

    let resources = match selector_name.as_str() {
        "count" => {
            for (k, _, _) in &keyed {
                if !CATEGORIES.contains(&k.as_str()) {
                    ctx.err(format!("[{k}] is not a plural category (zero, one, two, few, many, other)"));
                }
            }
            match keyed.iter().find(|(_, _, d)| *d) {
                Some((k, _, _)) if k == "other" => {}
                _ => ctx.err("the default variant must be *[other]"),
            }
            let mut items: Vec<(String, String)> = keyed.into_iter().map(|(k, t, _)| (k, t)).collect();
            items.sort_by_key(|(k, _)| CATEGORIES.iter().position(|c| c == k).unwrap_or(usize::MAX));
            vec![Resource::Plurals { name, items }]
        }
        "gender" => {
            if !keyed.iter().any(|(_, _, d)| *d) {
                ctx.err("a gender select needs a default variant (*[male])");
            }
            keyed
                .into_iter()
                .map(|(k, value, _)| Resource::String { name: format!("{name}{separator}{k}"), value })
                .collect()
        }
        other => {
            ctx.err(format!("selector ${other} is not supported; use $count (plurals) or $gender"));
            Vec::new()
        }
    };
    let mut vars = ctx.order.clone();
    vars.sort();
    (resources, vars)
}

fn convert(source: &str, lang: &str, errors: &mut Vec<String>) -> Exported {
    let parsed = match fluent_syntax::parser::parse(source) {
        Ok(r) => r,
        Err((r, errs)) => {
            for e in errs {
                errors.push(format!("{lang}: syntax error: {e:?}"));
            }
            r
        }
    };
    let mut local = Vec::new();
    let mut resources = Vec::new();
    let mut ios = Vec::new();
    let mut variables = BTreeMap::new();
    for entry in &parsed.body {
        match entry {
            // 050: notification lines are built on the server; no app shows them from its catalog.
            Entry::Message(m) if m.id.name.starts_with("notify-") => {}
            Entry::Message(m) => {
                let (res, vars) = convert_message(m, Target::Android, &mut local);
                resources.extend(res);
                // The lint findings are identical for both targets; report them once.
                ios.extend(convert_message(m, Target::Ios, &mut Vec::new()).0);
                variables.insert(m.id.name.to_string(), vars);
            }
            Entry::Term(t) => local.push(format!("-{}: terms are not supported", t.id.name)),
            Entry::Junk { content } => local.push(format!("junk: {}", content.lines().next().unwrap_or(""))),
            _ => {}
        }
    }
    errors.extend(local.into_iter().map(|e| format!("{lang}: {e}")));

    // Resource names must be unique after "-" -> "_".
    let mut seen = BTreeMap::new();
    for r in &resources {
        let n = match r {
            Resource::String { name, .. } | Resource::Plurals { name, .. } => name,
        };
        if seen.insert(n.clone(), ()).is_some() {
            errors.push(format!("{lang}: duplicate Android resource name `{n}`"));
        }
    }
    Exported { resources, ios, variables }
}

fn render(lang: &str, resources: &[Resource]) -> String {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    let _ = writeln!(out, "<!-- Generated by `cargo run -p i18n-export` from locales/{lang}.ftl. Do not edit. -->");
    out.push_str("<resources>\n");
    for r in resources {
        match r {
            Resource::String { name, value } => {
                let _ = writeln!(out, "    <string name=\"{name}\">{value}</string>");
            }
            Resource::Plurals { name, items } => {
                let _ = writeln!(out, "    <plurals name=\"{name}\">");
                for (q, v) in items {
                    let _ = writeln!(out, "        <item quantity=\"{q}\">{v}</item>");
                }
                out.push_str("    </plurals>\n");
            }
        }
    }
    out.push_str("</resources>\n");
    out
}

/// One language's value for a String Catalog key.
#[derive(Debug, PartialEq, Eq)]
enum CatalogValue {
    Unit(String),
    Plural(Vec<(String, String)>),
}

fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            // Xcode writes `\/` for `/`; matching it keeps Xcode from rewriting the file.
            '/' => out.push_str("\\/"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn unit_json(indent: &str, value: &str) -> String {
    format!(
        "{{\n{indent}  \"stringUnit\" : {{\n{indent}    \"state\" : \"translated\",\n{indent}    \"value\" : {}\n{indent}  }}\n{indent}}}",
        json_string(value)
    )
}

/// Render the String Catalog in Xcode's own layout (2-space indent, ` : `), so opening the file in
/// Xcode does not rewrite it. Keys, languages and plural categories are sorted.
fn render_catalog(per_lang: &[(&str, &[Resource])], source_language: &str) -> String {
    let mut keys: BTreeMap<String, BTreeMap<String, CatalogValue>> = BTreeMap::new();
    for (lang, resources) in per_lang {
        for r in *resources {
            let (key, value) = match r {
                Resource::String { name, value } => (name, CatalogValue::Unit(value.clone())),
                Resource::Plurals { name, items } => (name, CatalogValue::Plural(items.clone())),
            };
            keys.entry(key.clone()).or_default().insert((*lang).to_string(), value);
        }
    }

    let mut out = String::from("{\n");
    let _ = writeln!(out, "  \"sourceLanguage\" : {},", json_string(source_language));
    if keys.is_empty() {
        out.push_str("  \"strings\" : {\n\n  },\n");
    } else {
        out.push_str("  \"strings\" : {\n");
        for (i, (key, langs)) in keys.iter().enumerate() {
            let _ = writeln!(out, "    {} : {{", json_string(key));
            out.push_str("      \"extractionState\" : \"manual\",\n");
            out.push_str("      \"localizations\" : {\n");
            for (j, (lang, value)) in langs.iter().enumerate() {
                let last = j + 1 == langs.len();
                match value {
                    CatalogValue::Unit(text) => {
                        let _ = write!(out, "        {} : {}", json_string(lang), unit_json("        ", text));
                    }
                    CatalogValue::Plural(items) => {
                        let mut sorted: Vec<&(String, String)> = items.iter().collect();
                        sorted.sort_by(|a, b| a.0.cmp(&b.0));
                        // The selector is always argument 1.
                        let references_count = sorted.iter().any(|(_, text)| text.contains("%1$lld"));
                        let (pad, open, close) = if references_count {
                            ("", "", "")
                        } else {
                            ("    ", "\"substitutions\" : {\n            \"count\" : {\n              \"argNum\" : 1,\n              \"formatSpecifier\" : \"lld\",\n              ", "}\n          }\n")
                        };
                        let _ = writeln!(out, "        {} : {{", json_string(lang));
                        if references_count {
                            out.push_str("          \"variations\" : {\n");
                        } else {
                            out.push_str("          \"stringUnit\" : {\n            \"state\" : \"translated\",\n            \"value\" : \"%#@count@\"\n          },\n          ");
                            out.push_str(open);
                            out.push_str("\"variations\" : {\n");
                        }
                        let _ = writeln!(out, "{pad}            \"plural\" : {{");
                        let item_indent = format!("{pad}              ");
                        for (k, (category, text)) in sorted.iter().enumerate() {
                            let _ = write!(out, "{item_indent}{} : {}", json_string(category), unit_json(&item_indent, text));
                            out.push_str(if k + 1 < sorted.len() { ",\n" } else { "\n" });
                        }
                        let _ = writeln!(out, "{pad}            }}");
                        let _ = writeln!(out, "{pad}          }}");
                        out.push_str(close);
                        out.push_str("        }");
                    }
                }
                out.push_str(if last { "\n" } else { ",\n" });
            }
            out.push_str("      }\n");
            out.push_str(if i + 1 < keys.len() { "    },\n" } else { "    }\n" });
        }
        out.push_str("  },\n");
    }
    out.push_str("  \"version\" : \"1.0\"\n}\n");
    out
}

/// Cross-language lint: same ids and same variables as Arabic.
fn parity(all: &[(&str, &Exported)], errors: &mut Vec<String>) {
    let (_, source) = all[0];
    for (lang, ex) in &all[1..] {
        for (id, vars) in &source.variables {
            match ex.variables.get(id) {
                None => errors.push(format!("{lang}: missing message `{id}` (present in ar)")),
                Some(v) if v != vars => errors.push(format!("{lang}: `{id}` uses variables {v:?}, ar uses {vars:?}")),
                _ => {}
            }
        }
        for id in ex.variables.keys() {
            if !source.variables.contains_key(id) {
                errors.push(format!("{lang}: `{id}` is not in ar"));
            }
        }
    }
}

/// Arabic plurals must carry all six categories.
fn arabic_categories(ex: &Exported, errors: &mut Vec<String>) {
    for r in &ex.resources {
        if let Resource::Plurals { name, items } = r {
            for c in CATEGORIES {
                if !items.iter().any(|(q, _)| q == c) {
                    errors.push(format!("ar: plural `{name}` lacks `{c}`"));
                }
            }
        }
    }
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run(check: bool) -> Result<(), Vec<String>> {
    let root = repo_root();
    let mut errors = Vec::new();
    let mut exported = Vec::new();
    for (lang, _) in TARGETS {
        let path = root.join("locales").join(format!("{lang}.ftl"));
        match std::fs::read_to_string(&path) {
            Ok(src) => exported.push((lang, convert(&src, lang, &mut errors))),
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
    }
    if exported.len() == TARGETS.len() {
        let refs: Vec<(&str, &Exported)> = exported.iter().map(|(l, e)| (*l, e)).collect();
        parity(&refs, &mut errors);
        arabic_categories(&exported[0].1, &mut errors);
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut outputs: Vec<(PathBuf, String, usize)> = Vec::new();
    for ((lang, dir), (_, ex)) in TARGETS.iter().zip(&exported) {
        let target = root.join("android/app/src/main/res").join(dir).join("strings.xml");
        outputs.push((target, render(lang, &ex.resources), ex.resources.len()));
    }
    let per_lang: Vec<(&str, &[Resource])> = exported.iter().map(|(l, e)| (*l, e.ios.as_slice())).collect();
    let catalog = render_catalog(&per_lang, TARGETS[0].0);
    let entries = catalog.matches("\"extractionState\"").count();
    outputs.push((root.join(IOS_CATALOG), catalog, entries));

    for (target, text, count) in &outputs {
        if check {
            if std::fs::read_to_string(target).ok().as_deref() != Some(text.as_str()) {
                return Err(vec![format!("{} is out of date; run `cargo run -p i18n-export`", target.display())]);
            }
        } else {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| vec![e.to_string()])?;
            }
            std::fs::write(target, text).map_err(|e| vec![format!("{}: {e}", target.display())])?;
            println!("wrote {} ({count} resources)", target.strip_prefix(&root).unwrap_or(target).display());
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let check = std::env::args().any(|a| a == "--check");
    match run(check) {
        Ok(()) => ExitCode::SUCCESS,
        Err(errors) => {
            for e in &errors {
                eprintln!("i18n-export: {e}");
            }
            eprintln!("i18n-export: {} problem(s)", errors.len());
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lint(src: &str) -> (Vec<Resource>, Vec<String>) {
        let mut errors = Vec::new();
        let ex = convert(src, "t", &mut errors);
        (ex.resources, errors)
    }

    #[test]
    fn plain_and_variables() {
        let (r, e) = lint("greet-user = مرحبًا { $name }، لديك { $count } رسائل\n");
        assert!(e.is_empty(), "{e:?}");
        assert_eq!(r, vec![Resource::String { name: "greet_user".into(), value: "مرحبًا %1$s، لديك %2$d رسائل".into() }]);
    }

    #[test]
    fn escapes_android_specials() {
        let (r, e) = lint("a = L'école & <b>\nb = @home\n");
        assert!(e.is_empty(), "{e:?}");
        assert_eq!(r[0], Resource::String { name: "a".into(), value: "L\\'école &amp; &lt;b&gt;".into() });
        assert_eq!(r[1], Resource::String { name: "b".into(), value: "\\@home".into() });
    }

    #[test]
    fn plurals() {
        let (r, e) = lint("n =\n    { $count ->\n        [one] one { $count }\n       *[other] many { $count }\n    }\n");
        assert!(e.is_empty(), "{e:?}");
        assert_eq!(
            r,
            vec![Resource::Plurals {
                name: "n".into(),
                items: vec![("one".into(), "one %1$d".into()), ("other".into(), "many %1$d".into())]
            }]
        );
    }

    #[test]
    fn gender_becomes_suffixed_keys() {
        let (r, e) = lint("t =\n    { $gender ->\n        [female] F\n       *[male] M\n    }\n");
        assert!(e.is_empty(), "{e:?}");
        assert_eq!(
            r,
            vec![
                Resource::String { name: "t_female".into(), value: "F".into() },
                Resource::String { name: "t_male".into(), value: "M".into() },
            ]
        );
    }

    fn ios(src: &str) -> Vec<Resource> {
        let mut errors = Vec::new();
        let ex = convert(src, "t", &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        ex.ios
    }

    const ARABIC_PLURAL: &str = "n =\n    { $count ->\n        [zero] z { $count }\n        [one] o { $count }\n        [two] t { $count }\n        [few] f { $count }\n        [many] m { $count }\n       *[other] x { $count }\n    }\n";

    #[test]
    fn ios_placeholders_are_positional_by_first_appearance() {
        let r = ios("greet-user = مرحبًا { $name }، لديك { $count } رسائل في { $name }\n");
        assert_eq!(
            r,
            vec![Resource::String { name: "greet-user".into(), value: "مرحبًا %1$@، لديك %2$lld رسائل في %1$@".into() }]
        );
    }

    #[test]
    fn ios_selector_is_numbered_first() {
        let r = ios("n =\n    { $count ->\n        [one] { $school }: { $count }\n       *[other] { $school }: { $count }\n    }\n");
        let Resource::Plurals { items, .. } = &r[0] else { panic!("{r:?}") };
        assert_eq!(items[0].1, "%2$@: %1$lld");
    }

    #[test]
    fn ios_count_select_keeps_all_six_arabic_categories() {
        let r = ios(ARABIC_PLURAL);
        let Resource::Plurals { name, items } = &r[0] else { panic!("{r:?}") };
        assert_eq!(name, "n");
        let cats: Vec<&str> = items.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(cats, CATEGORIES);
        assert_eq!(items[0].1, "z %1$lld");

        let catalog = render_catalog(&[("ar", &r)], "ar");
        for c in CATEGORIES {
            assert!(catalog.contains(&format!("\"{c}\" : {{")), "{c} missing in {catalog}");
        }
        assert!(catalog.contains("\"variations\" : {\n            \"plural\" : {"));
        assert!(catalog.contains("\"value\" : \"m %1$lld\""));
    }

    #[test]
    fn ios_plural_keeps_only_categories_a_language_defines() {
        let r = ios("n =\n    { $count ->\n        [one] a\n       *[other] b\n    }\n");
        let catalog = render_catalog(&[("en", &r)], "ar");
        assert!(catalog.contains("\"one\" : {") && catalog.contains("\"other\" : {"));
        assert!(!catalog.contains("\"few\"") && !catalog.contains("\"zero\""));
    }

    #[test]
    fn ios_plural_without_the_number_uses_a_substitution() {
        let r = ios("n =\n    { $count ->\n        [one] { $n } pupil\n       *[other] { $n } pupils\n    }\n");
        let catalog = render_catalog(&[("fr", &r)], "ar");
        assert!(catalog.contains("\"value\" : \"%#@count@\""), "{catalog}");
        assert!(catalog.contains("\"argNum\" : 1,\n              \"formatSpecifier\" : \"lld\""), "{catalog}");
        assert!(catalog.contains("\"value\" : \"%2$@ pupils\""), "{catalog}");
        let with_number = ios("n =\n    { $count ->\n        [one] One\n       *[other] { $count } more\n    }\n");
        assert!(!render_catalog(&[("fr", &with_number)], "ar").contains("substitutions"));
    }

    #[test]
    fn ios_gender_becomes_dash_suffixed_keys() {
        let r = ios("t-g =\n    { $gender ->\n        [female] F\n       *[male] M\n    }\n");
        assert_eq!(
            r,
            vec![
                Resource::String { name: "t-g-female".into(), value: "F".into() },
                Resource::String { name: "t-g-male".into(), value: "M".into() },
            ]
        );
    }

    #[test]
    fn ios_does_not_apply_android_escaping() {
        let r = ios("a = L'école & <b> @home\n");
        assert_eq!(r, vec![Resource::String { name: "a".into(), value: "L'école & <b> @home".into() }]);
    }

    #[test]
    fn catalog_escapes_json_and_is_stable() {
        let r = vec![Resource::String { name: "k".into(), value: "say \"hi\"\nback\\slash\ttab".into() }];
        let ar: &[Resource] = &r;
        let catalog = render_catalog(&[("ar", ar), ("fr", ar)], "ar");
        assert!(catalog.contains(r#""value" : "say \"hi\"\nback\\slash\ttab""#), "{catalog}");
        assert!(catalog.starts_with("{\n  \"sourceLanguage\" : \"ar\",\n  \"strings\" : {\n    \"k\" : {\n      \"extractionState\" : \"manual\""));
        assert!(catalog.ends_with("  \"version\" : \"1.0\"\n}\n"));
        assert_eq!(catalog, render_catalog(&[("ar", ar), ("fr", ar)], "ar"));
    }

    #[test]
    fn catalog_is_valid_json_with_the_expected_shape() {
        let mut errors = Vec::new();
        let ar = convert(&format!("{ARABIC_PLURAL}p = x \"q\" {{ $name }}\n"), "ar", &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        let catalog = render_catalog(&[("ar", &ar.ios)], "ar");
        // Brace and bracket balance outside strings is a cheap structural check without a JSON crate.
        let mut depth = 0i32;
        let mut in_str = false;
        let mut esc = false;
        for c in catalog.chars() {
            if in_str {
                match (esc, c) {
                    (true, _) => esc = false,
                    (false, '\\') => esc = true,
                    (false, '"') => in_str = false,
                    _ => {}
                }
            } else {
                match c {
                    '"' => in_str = true,
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    _ => {}
                }
            }
            assert!(depth >= 0);
        }
        assert_eq!((depth, in_str), (0, false));
    }

    #[test]
    fn lint_rejects_unsupported_constructs() {
        for bad in [
            "-term = x\n",
            "a = x\n    .attr = y\n",
            "a = { b }\nb = y\n",
            "a = { NUMBER($n) }\n",
            "a = { 3 }\n",
            "a = 100%\n",
            "a =\n    { $x ->\n       *[one] a\n    }\n",
            "a =\n    { $count ->\n        [1] a\n       *[other] b\n    }\n",
            "a =\n    { $count ->\n        [one] a\n        [other] b\n    }\n",
            "a =\n    { $count ->\n        [many] a\n       *[some] b\n    }\n",
            "a = x { $gender ->\n        [f] a\n       *[m] b\n    }\n",
            "a =\n    { $gender ->\n        [female] a\n        [male] b\n    }\n",
        ] {
            let (_, e) = lint(bad);
            assert!(!e.is_empty(), "should be rejected: {bad:?}");
        }
    }

    #[test]
    fn parity_checks_ids_and_variables() {
        let mut e = Vec::new();
        let ar = convert("a = { $x }\nb = y\n", "ar", &mut e);
        let fr = convert("a = { $y }\nc = z\n", "fr", &mut e);
        assert!(e.is_empty());
        parity(&[("ar", &ar), ("fr", &fr)], &mut e);
        assert_eq!(e.len(), 3, "{e:?}");
    }

    #[test]
    fn arabic_needs_all_categories() {
        let mut e = Vec::new();
        let ar = convert("n =\n    { $count ->\n        [one] a\n       *[other] b\n    }\n", "ar", &mut e);
        arabic_categories(&ar, &mut e);
        assert_eq!(e.len(), 4);
    }

    #[test]
    fn real_catalogs_pass_the_lint() {
        let root = repo_root();
        let mut errors = Vec::new();
        let mut all = Vec::new();
        for (lang, _) in TARGETS {
            let src = std::fs::read_to_string(root.join("locales").join(format!("{lang}.ftl"))).unwrap();
            all.push((lang, convert(&src, lang, &mut errors)));
        }
        let refs: Vec<(&str, &Exported)> = all.iter().map(|(l, e)| (*l, e)).collect();
        parity(&refs, &mut errors);
        arabic_categories(&all[0].1, &mut errors);
        assert!(errors.is_empty(), "{errors:#?}");
    }

    #[test]
    fn students_guardians_and_import_keys_exist_in_all_locales() {
        let root = repo_root();
        let mut errors = Vec::new();
        let mut exported = BTreeMap::new();
        for (lang, _) in TARGETS {
            let src = std::fs::read_to_string(root.join("locales").join(format!("{lang}.ftl"))).unwrap();
            exported.insert(lang, convert(&src, lang, &mut errors));
        }
        assert!(errors.is_empty(), "{errors:#?}");
        let ar = &exported["ar"].variables;
        let fr = &exported["fr"].variables;
        let en = &exported["en"].variables;
        for prefix in ["students-", "guardians-", "import-", "store-shot-", "privacy-"] {
            let ar_keys: Vec<&String> = ar.keys().filter(|k| k.starts_with(prefix)).collect();
            assert!(!ar_keys.is_empty(), "expected `{prefix}*` keys in locales/ar.ftl");
            for key in ar_keys {
                assert_eq!(fr.get(key), ar.get(key), "fr.ftl key `{key}` missing or mismatched");
                assert_eq!(en.get(key), ar.get(key), "en.ftl key `{key}` missing or mismatched");
            }
            for (lang, vars) in [("fr", fr), ("en", en)] {
                for key in vars.keys().filter(|k| k.starts_with(prefix)) {
                    assert!(ar.contains_key(key), "{lang}.ftl has `{key}` which is missing from ar.ftl");
                }
            }
        }
    }
}
