//! Translation layer (constitution I: no user-facing string is hard-coded).
//!
//! - The Fluent catalogs `locales/ar.ftl` (source of truth), `fr.ftl` and `en.ftl` are embedded
//!   at compile time.
//! - Arabic plurals (zero, one, two, few, many, other) come from Fluent's plural rules
//!   (`intl_pluralrules`). Known upstream limit: counts of 100 and above do not apply `n % 100`
//!   (103 selects `other`, not `few`); every count in the catalog is below 100.
//! - A `$gender` selector takes `male` or `female` ([`Args::gender`]).
//! - Lookup falls back to Arabic, then to the message id.
//! - Numbers passed as arguments are rendered in the school's digit system.
//!
//! Askama: the app crate registers [`t`] (or [`Translator::t`]) as a filter/helper, for example
//! `pub fn t(key: impl Display, tr: &Translator) -> askama::Result<String> { Ok(i18n::t(key, tr)) }`
//! in its `filters` module, used as `{{ "sign-in-title"|t(tr) }}`; templates may also call
//! `{{ tr.t("sign-in-title") }}` directly. Strings with arguments use `tr.t_args(key, &args)`.
//!
//! No I/O; builds for `wasm32-unknown-unknown`.

use std::cell::Cell;
use std::fmt::Display;
use std::sync::OnceLock;

use arabic::DigitSystem;
use arabic::digits::localise_digits;
use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use intl_memoizer::concurrent::IntlLangMemoizer;
use unic_langid::LanguageIdentifier;

const AR_FTL: &str = include_str!("../../../locales/ar.ftl");
const FR_FTL: &str = include_str!("../../../locales/fr.ftl");
const EN_FTL: &str = include_str!("../../../locales/en.ftl");

/// A supported interface language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    Ar,
    Fr,
    En,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::Ar, Lang::Fr, Lang::En];
    /// The fallback and source language.
    pub const DEFAULT: Lang = Lang::Ar;

    pub fn code(self) -> &'static str {
        match self {
            Lang::Ar => "ar",
            Lang::Fr => "fr",
            Lang::En => "en",
        }
    }

    pub fn parse(s: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code() == s)
    }

    /// `rtl` or `ltr`, for the `dir` attribute of `<html>`.
    pub fn dir(self) -> &'static str {
        match self {
            Lang::Ar => "rtl",
            Lang::Fr | Lang::En => "ltr",
        }
    }

    pub fn source(self) -> &'static str {
        match self {
            Lang::Ar => AR_FTL,
            Lang::Fr => FR_FTL,
            Lang::En => EN_FTL,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Grammatical gender for the `$gender` selector. Anything not female selects the default
/// (male) variant, as in the catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gender {
    Male,
    Female,
}

/// Message arguments. Numbers drive plural selection and are shown in the school's digits.
#[derive(Default)]
pub struct Args<'a>(FluentArgs<'a>);

impl<'a> Args<'a> {
    pub fn new() -> Self {
        Self(FluentArgs::new())
    }

    /// A number (plural selector `$count`, or shown value).
    pub fn num(mut self, name: &'a str, value: i64) -> Self {
        self.0.set(name, FluentValue::from(value));
        self
    }

    /// A string. Not touched by digit conversion: format digits first when they must follow the
    /// school setting.
    pub fn str(mut self, name: &'a str, value: impl Into<String>) -> Self {
        self.0.set(name, FluentValue::from(value.into()));
        self
    }

    /// Sets `$gender` to `male` or `female`.
    pub fn gender(self, g: Gender) -> Self {
        self.str(
            "gender",
            if g == Gender::Female {
                "female"
            } else {
                "male"
            },
        )
    }
}

type Bundle = FluentBundle<FluentResource>;

thread_local! {
    static DIGITS: Cell<DigitSystem> = const { Cell::new(DigitSystem::Latn) };
}

fn format_number(value: &FluentValue<'_>, _memoizer: &IntlLangMemoizer) -> Option<String> {
    match value {
        FluentValue::Number(n) => {
            let digits = DIGITS.with(Cell::get);
            Some(localise_digits(&n.as_string(), digits))
        }
        _ => None,
    }
}

fn build_bundle(lang: Lang) -> Bundle {
    let id: LanguageIdentifier = lang.code().parse().expect("static language code");
    let mut bundle = FluentBundle::new_concurrent(vec![id]);
    // No FSI/PDI marks around placeables: callers isolate emails and IDs with `arabic::bidi`.
    bundle.set_use_isolating(false);
    bundle.set_formatter(Some(format_number));
    let resource =
        FluentResource::try_new(lang.source().to_string()).unwrap_or_else(|(res, _)| res);
    let _ = bundle.add_resource(resource);
    bundle
}

/// The three embedded catalogs.
pub struct Catalog {
    bundles: [Bundle; 3],
}

/// The process-wide catalog, built on first use.
pub fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| Catalog {
        bundles: [
            build_bundle(Lang::Ar),
            build_bundle(Lang::Fr),
            build_bundle(Lang::En),
        ],
    })
}

impl Catalog {
    /// Format a message in exactly this language. `None` when it has no such message or the
    /// message cannot be formatted with the given arguments.
    pub fn format_exact(
        &self,
        lang: Lang,
        key: &str,
        args: Option<&Args<'_>>,
        digits: DigitSystem,
    ) -> Option<String> {
        let bundle = &self.bundles[lang.index()];
        let pattern = bundle.get_message(key)?.value()?;
        let mut errors = Vec::new();
        let previous = DIGITS.with(|d| d.replace(digits));
        let text = bundle.format_pattern(pattern, args.map(|a| &a.0), &mut errors);
        DIGITS.with(|d| d.set(previous));
        errors.is_empty().then(|| text.into_owned())
    }

    /// Look up `key` in `lang`, falling back to Arabic, then to the key itself.
    pub fn lookup(
        &self,
        lang: Lang,
        key: &str,
        args: Option<&Args<'_>>,
        digits: DigitSystem,
    ) -> String {
        self.format_exact(lang, key, args, digits)
            .or_else(|| {
                (lang != Lang::DEFAULT)
                    .then(|| self.format_exact(Lang::DEFAULT, key, args, digits))
                    .flatten()
            })
            .unwrap_or_else(|| key.to_string())
    }

    /// Message ids of a language's catalog, in file order.
    pub fn message_ids(lang: Lang) -> Vec<String> {
        use fluent_syntax::ast::Entry;
        match fluent_syntax::parser::parse(lang.source()) {
            Ok(res) | Err((res, _)) => res
                .body
                .iter()
                .filter_map(|e| match e {
                    Entry::Message(m) => Some(m.id.name.to_string()),
                    _ => None,
                })
                .collect(),
        }
    }
}

/// A language and a digit system: everything a page needs to translate.
#[derive(Clone, Copy, Debug)]
pub struct Translator {
    pub lang: Lang,
    pub digits: DigitSystem,
}

impl Translator {
    pub fn new(lang: Lang, digits: DigitSystem) -> Self {
        Self { lang, digits }
    }

    /// Message without arguments.
    pub fn t(&self, key: &str) -> String {
        catalog().lookup(self.lang, key, None, self.digits)
    }

    /// Message with arguments.
    pub fn t_args(&self, key: &str, args: &Args<'_>) -> String {
        catalog().lookup(self.lang, key, Some(args), self.digits)
    }
}

/// Askama-friendly helper: `{{ "key"|t(tr) }}` once wrapped in the app's `filters` module.
pub fn t(key: impl Display, tr: &Translator) -> String {
    tr.t(&key.to_string())
}

#[cfg(test)]
mod tests;
