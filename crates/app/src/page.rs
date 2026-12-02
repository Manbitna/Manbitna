//! What every signed-in page and API response shares (feature 001 T041 to T046): the person's
//! language and digits, the layout of a school, the header with the school and the active role
//! (FR-013), the context switcher, and the access policy applied to the request's actor.
//!
//! Nothing here reads the database: pages call it with the [`db::context::Actor`] that
//! `app.begin_request` returned, so a page that was refused never reaches this code.

use arabic::DigitSystem;
use db::context::{Actor, MembershipChoice};
use design::{PALETTES, Typeface};
use domain::{Action, Decision, Member, Resource, Role};
use i18n::{Lang, Translator};

use crate::http::request_nonce;
use crate::layout::Layout;
use crate::nav::{self, NavView};
use crate::ui::{Membership, Switcher};

/// The language and digits of a signed-in person: their own language preference, else the
/// school's default language, else Arabic; the school's digit system (research R10).
pub fn translator_for_actor(actor: &Actor) -> Translator {
    let lang = actor
        .preferred_language
        .as_deref()
        .and_then(Lang::parse)
        .or_else(|| Lang::parse(&actor.school.default_language))
        .unwrap_or(Lang::DEFAULT);
    Translator::new(lang, DigitSystem::from_code(&actor.school.digit_system).unwrap_or(DigitSystem::Latn))
}

/// The base layout for a school's page: the school's palette and typeface, the person's language
/// and appearance.
pub fn layout_for_actor(actor: &Actor, tr: Translator, title: impl Into<String>) -> Layout {
    let mut layout = Layout::arabic(title, request_nonce(), tr.t("skip-to-content"));
    layout.lang = tr.lang.code();
    layout.dir = tr.lang.dir();
    layout.palette = PALETTES.iter().find(|p| p.id == actor.school.palette_id).map(|p| p.id);
    layout.typeface = Typeface::from_id(&actor.school.typeface).unwrap_or(design::DEFAULT_TYPEFACE).id();
    layout.theme = match actor.appearance.as_str() {
        "light" => Some("light"),
        "dark" => Some("dark"),
        _ => None,
    };
    // A demo build shows its bar on every signed-in page; the product has no such code.
    #[cfg(feature = "demo")]
    {
        layout.banner = crate::demo::bar::html(actor, tr);
    }
    layout
}

/// The layout of a school's page for someone with no account yet (the invitation landing): the
/// school's identity and default language, Western or Arabic-Indic digits as the school set them.
pub fn layout_for_school(
    palette_id: &str,
    typeface: &str,
    tr: Translator,
    title: impl Into<String>,
) -> Layout {
    let mut layout = Layout::arabic(title, request_nonce(), tr.t("skip-to-content"));
    layout.lang = tr.lang.code();
    layout.dir = tr.lang.dir();
    layout.palette = PALETTES.iter().find(|p| p.id == palette_id).map(|p| p.id);
    layout.typeface = Typeface::from_id(typeface).unwrap_or(design::DEFAULT_TYPEFACE).id();
    layout
}

/// The layout outside any school: ink, the device's appearance.
pub fn layout_public(tr: Translator, title: impl Into<String>) -> Layout {
    let mut layout = Layout::arabic(title, request_nonce(), tr.t("skip-to-content"));
    layout.lang = tr.lang.code();
    layout.dir = tr.lang.dir();
    layout
}

/// A person's name as the pages show it: the Arabic name, else the Latin one.
pub fn display_name(name_ar: Option<&str>, name_latin: Option<&str>) -> String {
    name_ar
        .filter(|n| !n.trim().is_empty())
        .or(name_latin)
        .unwrap_or_default()
        .to_string()
}

/// Prefer the name's script for the reader's language, falling back to the other stored name.
pub fn display_name_for(lang: Lang, name_ar: Option<&str>, name_latin: Option<&str>) -> String {
    match lang {
        Lang::Ar => display_name(name_ar, name_latin),
        Lang::Fr | Lang::En => display_name(name_latin, name_ar),
    }
}

/// The actor as the access policy sees it.
pub fn member(actor: &Actor) -> Member {
    Member {
        school_id: actor.school_id,
        membership_id: actor.membership_id,
        person_id: actor.person_id,
        role: actor.role,
        grants: actor.permissions.clone(),
    }
}

/// Whether the actor may do `action` in their own school (the policy of `crates/domain`). Actions
/// that need a relationship (a guardian's child) are not decided here: they are refused.
pub fn may(actor: &Actor, action: Action) -> bool {
    matches!(
        domain::can(&domain::Actor::Member(member(actor)), action, &Resource::School(actor.school_id)),
        Decision::Allow
    )
}

/// The header of a signed-in page: the school, the active role and the person (FR-013), and the
/// context switcher the header opens.
#[derive(Clone, Debug)]
pub struct Shell {
    pub school: String,
    /// The school's logo (`/logos/{key}`); empty shows the Manbitna icon in the school's palette.
    pub logo_url: String,
    /// "role · person", shown under the school name.
    pub person_line: String,
    pub switch_label: String,
    pub switcher: Switcher,
    /// The small Manbitna endorsement of the footer (FR-004).
    pub endorsement: String,
    pub admin_label: String,
    /// Where the school administration starts; empty when the role has none.
    pub admin_href: String,
    /// The school settings page; empty unless the role may change them (director, or administrator
    /// with `manage_roles`).
    pub settings_href: String,
    /// The side navigation and the phone tab bar (FR-012); `None` when the role has only a home.
    pub nav: Option<NavView>,
    entries: Vec<nav::Entry>,
    tr: Translator,
}

/// The path of a school's logo, empty when it has none.
pub fn logo_path(key: Option<&str>) -> String {
    key.map_or_else(String::new, |k| format!("/logos/{k}"))
}

/// The URL of a role's home.
pub fn home_path(slug: &str, role: Role) -> String {
    format!("/s/{slug}/{}/", role.as_str())
}

impl Shell {
    /// `memberships` are the caller's usable memberships (`app.my_memberships`), for the switcher.
    pub fn new(actor: &Actor, tr: Translator, memberships: &[MembershipChoice]) -> Shell {
        let school = actor.school.name_ar.clone();
        let person = display_name_for(tr.lang, actor.person_name_ar.as_deref(), actor.person_name_latin.as_deref());
        let role_name = tr.t(actor.role.message_key());
        let rows = memberships
            .iter()
            .filter_map(|m| {
                let role = m.role.as_deref().and_then(Role::parse)?;
                let slug = m.school_slug.as_deref()?;
                Some(Membership {
                    school: m.school_name_ar.clone().unwrap_or_default(),
                    role: tr.t(role.message_key()),
                    person: display_name_for(tr.lang, m.person_name_ar.as_deref(), m.person_name_latin.as_deref()),
                    href: home_path(slug, role),
                    current: m.membership_id == Some(actor.membership_id),
                })
            })
            .collect();
        let admin_href = if may(actor, Action::ViewPeople) {
            format!("/s/{}/{}/admin/people", actor.school.slug, actor.role.as_str())
        } else {
            String::new()
        };
        let settings_href = if may(actor, Action::ManageSettings) {
            format!("/s/{}/{}/admin/settings", actor.school.slug, actor.role.as_str())
        } else {
            String::new()
        };
        let entries = nav::items(&member(actor), &actor.school.slug, &[]);
        Shell {
            nav: nav::view(&entries, tr),
            entries,
            tr,
            school,
            logo_url: logo_path(actor.school.logo_object_key.as_deref()),
            person_line: format!("{role_name} · {person}"),
            switch_label: tr.t("nav-switch-context"),
            switcher: Switcher {
                id: "switcher".to_string(),
                title: tr.t("choose-title"),
                close_label: tr.t("action-close"),
                current_label: tr.t("context-current"),
                memberships: rows,
                account_label: tr.t("nav-account"),
                account_href: "/account".to_string(),
                signout_label: tr.t("action-sign-out"),
                signout_href: "/account/sign-out".to_string(),
                endorsement: tr.t("provider-endorsement"),
            },
            endorsement: tr.t("provider-endorsement"),
            admin_label: tr.t("nav-administration"),
            admin_href,
            settings_href,
        }
    }
}

impl Shell {
    /// Marks the navigation entry of the page at `path` (the request's path).
    #[must_use]
    pub fn at(mut self, path: &str) -> Shell {
        nav::mark(&mut self.entries, path);
        self.nav = nav::view(&self.entries, self.tr);
        self
    }

    /// Adds a guardian's children to the navigation (the pages of a guardian are their children's).
    #[must_use]
    pub fn with_children(mut self, actor: &Actor, children: &[nav::Child]) -> Shell {
        let current = self.entries.iter().find(|e| e.current).map(|e| e.href.clone());
        self.entries = nav::items(&member(actor), &actor.school.slug, children);
        if let Some(href) = current {
            nav::mark(&mut self.entries, &href);
        }
        self.nav = nav::view(&self.entries, self.tr);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_fall_back_from_arabic_to_latin() {
        assert_eq!(display_name(Some("أمينة"), Some("Amina")), "أمينة");
        assert_eq!(display_name(None, Some("Amina")), "Amina");
        assert_eq!(display_name(Some("  "), Some("Amina")), "Amina");
        assert_eq!(display_name(None, None), "");
    }

    #[test]
    fn names_prefer_the_readers_language_and_fall_back_to_the_other_script() {
        assert_eq!(display_name_for(Lang::Ar, Some("أمينة"), Some("Amina")), "أمينة");
        for lang in [Lang::Fr, Lang::En] {
            assert_eq!(display_name_for(lang, Some("أمينة"), Some("Amina")), "Amina");
            assert_eq!(display_name_for(lang, Some("أمينة"), None), "أمينة");
            assert_eq!(display_name_for(lang, Some("أمينة"), Some("  ")), "أمينة");
            assert_eq!(display_name_for(lang, None, None), "");
        }
        assert_eq!(display_name_for(Lang::Ar, None, Some("Amina")), "Amina");
        assert_eq!(display_name_for(Lang::Ar, Some("  "), Some("Amina")), "Amina");
    }

    #[test]
    fn a_home_path_names_the_school_and_the_role() {
        assert_eq!(home_path("sidr", Role::Teacher), "/s/sidr/teacher/");
        assert_eq!(home_path("nour", Role::FinanceOfficer), "/s/nour/finance_officer/");
    }
}
