//! What every signed-in page and API response shares (feature 001 T041 to T046): the person's
//! language and digits, the layout of a school, the header with the school and the active role
//! (FR-013), the context switcher, and the access policy applied to the request's actor.
//!
//! Nothing here reads the database: pages call it with the [`db::context::Actor`] that
//! `app.begin_request` returned, so a page that was refused never reaches this code.

use arabic::DigitSystem;
use db::context::{Actor, MembershipChoice};
use design::PALETTES;
use domain::{Action, Decision, Member, Resource, Role};
use i18n::{Args, Gender, Lang, Translator};

use crate::school_host::school_path;
use crate::http::request_nonce;
use crate::layout::Layout;
use crate::nav::{self, NavView};
use crate::places;
use crate::ui::{FormFailure, Membership, Switcher};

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

/// A validated return destination (027 FR-007, research R2): where "back" goes from a dated session
/// page, and the word naming it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReturnTo {
    pub href: String,
    /// Fluent message of "Back to …" for the destination, or the plain back label.
    pub label_key: &'static str,
    /// The destination's path without its query, in the `/s/{slug}/…` form the navigation entries use, so
    /// the page can keep that entry selected while a session is open (screens.md "Shared layout").
    pub nav_path: String,
}

/// Longest `ret` accepted, in bytes.
pub const RETURN_MAX: usize = 512;

/// The `ret` query parameter as a destination in the same school, or `None` (never an error: a bad
/// value is ignored). Accepted: `/s/{slug}/{role}/…` and, on a school's own host, `/{role}/…`.
/// Rejected: another school, a scheme or host, `//`, a backslash, control characters, an encoded
/// slash or backslash, a `..` segment, anything over [`RETURN_MAX`] bytes.
pub fn return_to(raw: Option<&str>, slug: &str) -> Option<ReturnTo> {
    let raw = raw?.trim();
    if raw.is_empty() || raw.len() > RETURN_MAX || !raw.starts_with('/') || raw.starts_with("//") {
        return None;
    }
    if raw.chars().any(|c| c.is_control() || c == '\\') {
        return None;
    }
    let lower = raw.to_ascii_lowercase();
    if lower.contains("%2f") || lower.contains("%5c") || lower.contains("%00") || raw.contains("//") || raw.split(['/', '?', '#']).any(|seg| seg == "..") {
        return None;
    }
    let path = raw.split(['?', '#']).next().unwrap_or(raw);
    let tail = match path.strip_prefix("/s/") {
        Some(rest) => {
            let rest = rest.strip_prefix(slug)?;
            if !rest.is_empty() && !rest.starts_with('/') {
                return None;
            }
            rest
        }
        None => path,
    };
    let mut parts = tail.trim_start_matches('/').split('/');
    domain::Role::parse(parts.next()?)?;
    let rest: Vec<&str> = parts.filter(|p| !p.is_empty()).collect();
    let label_key = match rest.as_slice() {
        [] => "return-home",
        ["registers", "outstanding"] => "return-late-registers",
        ["office", "today"] => "return-today",
        ["office", "sessions", ..] => "return-sessions",
        ["office", "timetables", ..] => "return-timetables",
        ["office", "groups", _, "timetable"] => "return-group-week",
        _ => "action-back",
    };
    let nav_path = if path.starts_with("/s/") { path.to_string() } else { format!("/s/{slug}{path}") };
    Some(ReturnTo { href: raw.to_string(), label_key, nav_path })
}

/// `href` with the current page as its `ret` (path and query, so filters survive the round trip).
/// Pages that would exceed [`RETURN_MAX`] link without one.
pub fn with_return(href: &str, here: &str) -> String {
    if here.len() > RETURN_MAX || here.is_empty() {
        return href.to_string();
    }
    let sep = if href.contains('?') { '&' } else { '?' };
    format!("{href}{sep}ret={}", crate::forms::url_encode(here))
}

/// The base layout for a school's page: the school's palette, the default style (012 research
/// R14), the person's language and appearance.
pub fn layout_for_actor(actor: &Actor, tr: Translator, title: impl Into<String>) -> Layout {
    let mut layout = Layout::arabic(title, request_nonce(), tr.t("skip-to-content"));
    layout.lang = tr.lang.code();
    layout.dir = tr.lang.dir();
    layout.palette = PALETTES.iter().find(|p| p.id == actor.school.palette_id).map(|p| p.id);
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
    tr: Translator,
    title: impl Into<String>,
) -> Layout {
    let mut layout = Layout::arabic(title, request_nonce(), tr.t("skip-to-content"));
    layout.lang = tr.lang.code();
    layout.dir = tr.lang.dir();
    layout.palette = PALETTES.iter().find(|p| p.id == palette_id).map(|p| p.id);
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
        crate::obs::decided(action, domain::can(&domain::Actor::Member(member(actor)), action, &Resource::School(actor.school_id))),
        Decision::Allow
    )
}

/// A role's title in agreement with the person's form of address (012 FR-019, research R11): `f`
/// takes the feminine form, anything else (unset included) the masculine one.
pub fn role_title(tr: Translator, role: Role, form_of_address: Option<&str>) -> String {
    let gender = if form_of_address == Some("f") { Gender::Female } else { Gender::Male };
    tr.t_args(&format!("{}-gendered", role.message_key()), &Args::new().gender(gender))
}

/// One tab of the page's entry.
#[derive(Clone, Debug)]
pub struct PlaceTab {
    pub id: &'static str,
    pub label: String,
    pub href: String,
    pub selected: bool,
}

/// The header of a signed-in page: the school, the active role and the person (FR-013), and the
/// context switcher the header opens.
#[derive(Clone, Debug)]
pub struct Shell {
    pub school: String,
    /// The school's logo (`/logos/{key}`); empty shows the Manbitna icon in the school's palette.
    pub logo_url: String,
    /// "role · person", shown under the school name on phones.
    pub person_line: String,
    /// The signed-in person and their gendered role title, at the foot of the rail (FR-014).
    pub person_name: String,
    pub role_title: String,
    /// The global search (FR-016, research R10); empty when the role may search nothing.
    pub search_href: String,
    pub push_membership: String,
    pub push_preferences_href: String,
    pub push_action: String,
    pub search_label: String,
    pub search_title: String,
    pub switch_label: String,
    pub switcher: Switcher,
    /// The notice of a failed enhanced write, for static/js/ui.js (015 FR-002).
    pub form_failure: FormFailure,
    pub push_offer: PushOfferLabels,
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
    bar: Vec<nav::Entry>,
    chat: bool,
    /// The address being shown ([`Shell::at`]).
    path: String,
    member: Member,
    slug: String,
    suggestions: bool,
    /// The tab row of the page (049 FR-014): empty without a second tab. `layouts/_place_tabs.html` prints it.
    pub tabs: Vec<PlaceTab>,
    /// The note about the new menu (049 FR-022), on the home only.
    pub menu_note: bool,
    /// The accessible name of that row.
    pub tabs_label: String,
    /// Where the back arrow of a page under «إدارة المدرسة» leads (049); empty on every other page.
    pub row_back: String,
    pub back_label: String,
    pub tr: Translator,
}

#[derive(Clone, Debug)]
pub struct PushOfferLabels {
    pub title: String,
    pub enable: String,
    pub later: String,
    pub install: String,
    pub blocked: String,
    pub settings: String,
    pub unavailable: String,
}

/// The path of a school's logo, empty when it has none.
pub fn logo_path(key: Option<&str>) -> String {
    key.map_or_else(String::new, |k| format!("/logos/{k}"))
}

/// The URL of a role's home.
pub fn home_path(slug: &str, role: Role) -> String {
    school_path(slug, format_args!("/{}/", role.as_str()))
}

impl Shell {
    /// `memberships` are the caller's usable memberships (`app.my_memberships`), for the switcher.
    pub fn new(actor: &Actor, tr: Translator, memberships: &[MembershipChoice], host: Option<&crate::school_host::SchoolHost>) -> Shell {
        let school = actor.school.name_ar.clone();
        let person = display_name_for(tr.lang, actor.person_name_ar.as_deref(), actor.person_name_latin.as_deref());
        let role_name = role_title(tr, actor.role, actor.form_of_address.as_deref());
        let rows = memberships
            .iter()
            .filter_map(|m| {
                let role = m.role.as_deref().and_then(Role::parse)?;
                let slug = m.school_slug.as_deref()?;
                Some(Membership {
                    school: m.school_name_ar.clone().unwrap_or_default(),
                    role: tr.t(role.message_key()),
                    person: display_name_for(tr.lang, m.person_name_ar.as_deref(), m.person_name_latin.as_deref()),
                    href: host.map_or_else(|| home_path(slug, role), |h| h.home(slug, role)),
                    current: m.membership_id == Some(actor.membership_id),
                })
            })
            .collect();
        let admin_href = if may(actor, Action::ViewPeople) {
            school_path(&actor.school.slug, format_args!("/{}/admin/people", actor.role.as_str()))
        } else {
            String::new()
        };
        let settings_href = if may(actor, Action::ManageSettings) {
            school_path(&actor.school.slug, format_args!("/{}/admin/settings", actor.role.as_str()))
        } else {
            String::new()
        };
        let mut entries = nav::items(&member(actor), &actor.school.slug);
        entries.retain(|e| e.id != "suggestions" || actor.suggestion_box);
        // 040 behaviour notes: the director's unread count on «ملاحظات السلوك» (FR-019).
        if let Some(e) = entries.iter_mut().find(|e| e.id == "behaviour-notes") {
            e.badge = u32::try_from(actor.behaviour_unread).unwrap_or(u32::MAX);
        }
        // 033 FR-015: without the school's opt-in the chat segment is absent. Whoever turns it on does so
        // on that page, so they keep it.
        let chat = actor.group_chat || (actor.role.is_office() && actor.has_permission(domain::Permission::ManageRoles));
        let bar = nav::phone_bar(&member(actor), &actor.school.slug, &entries, crate::web::office::scan::entrance_capable(actor), chat);
        Shell {
            nav: nav::view(&places::menu(&member(actor), &actor.school.slug, places::Facts::default(), "", None), &bar, tr),
            entries,
            bar,
            chat,
            path: String::new(),
            member: member(actor),
            slug: actor.school.slug.clone(),
            tabs: Vec::new(),
            menu_note: false,
            tabs_label: tr.t("nav-label"),
            row_back: String::new(),
            back_label: tr.t("action-back"),
            suggestions: actor.suggestion_box,
            tr,
            school,
            logo_url: logo_path(actor.school.logo_object_key.as_deref()),
            person_line: format!("{role_name} · {person}"),
            person_name: person,
            role_title: role_name,
            search_href: school_path(&actor.school.slug, format_args!("/{}/search", actor.role.as_str())),
            push_membership: actor.membership_id.to_string(),
            push_preferences_href: school_path(&actor.school.slug, format_args!("/{}/notifications/preferences", actor.role.as_str())),
            push_action: school_path(&actor.school.slug, format_args!("/{}/inbox/preferences/push", actor.role.as_str())),
            search_label: tr.t("spotlight-open"),
            search_title: tr.t("spotlight-title"),
            switch_label: tr.t("nav-switch-context"),
            form_failure: FormFailure {
                rejected: tr.t("form-failed-rejected"),
                unconfirmed: tr.t("form-failed-unconfirmed"),
                check: tr.t("form-failed-check"),
                retry: tr.t("form-failed-retry"),
            },
            switcher: Switcher {
                id: "switcher".to_string(),
                title: tr.t("choose-title"),
                close_label: tr.t("action-close"),
                current_label: tr.t("context-current"),
                memberships: rows,
                me_label: match actor.role {
                    Role::Teacher => tr.t("staff-me-title"),
                    Role::Student => tr.t("family-profile-title"),
                    _ => String::new(),
                },
                me_href: match actor.role {
                    Role::Teacher => school_path(&actor.school.slug, "/teacher/me"),
                    Role::Student => school_path(&actor.school.slug, "/student/profile"),
                    _ => String::new(),
                },
                account_label: tr.t("nav-account"),
                account_href: "/account".to_string(),
                signout_label: tr.t("action-sign-out"),
                signout_href: "/account/sign-out".to_string(),
                endorsement: tr.t("provider-endorsement"),
            },
            push_offer: PushOfferLabels {
                title: tr.t("web-push-offer"),
                enable: tr.t("inbox-push-enable"),
                later: tr.t("web-push-later"),
                install: tr.t("web-push-install"),
                blocked: tr.t("web-push-blocked"),
                settings: tr.t("inbox-alert-preferences"),
                unavailable: tr.t("inbox-push-unavailable"),
            },
            endorsement: tr.t("provider-endorsement"),
            admin_label: tr.t("nav-administration"),
            admin_href,
            settings_href,
        }
    }
}

impl Shell {
    pub fn with_notification_badge(mut self, count: i64) -> Self {
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == "notification-center") {
            entry.badge = u32::try_from(count).unwrap_or(u32::MAX);
            self.rebuild(None);
        }
        self
    }

    /// The School page's sections (033 FR-022): each title with its rows, badges included.
    pub fn school_sections(&self, actor: &Actor) -> Vec<(String, Vec<nav::Entry>)> {
        let scan = crate::web::office::scan::entrance_capable(actor);
        nav::school_sections(&member(actor), &actor.school.slug, &self.entries, scan)
            .into_iter()
            .map(|(key, rows)| (self.tr.t(key), rows))
            .collect()
    }

    /// The Messages segments of a phone (033 FR-025): one row on the announcements, conversations
    /// and suggestion box list pages, empty elsewhere (a thread or a draft has its back arrow) or when the role has only one of them.
    pub fn message_tabs(&self) -> Vec<crate::ui::Tab> {
        let rows: Vec<crate::ui::Tab> = nav::message_segments(&self.entries, self.chat)
            .into_iter()
            .map(|(key, e)| crate::ui::Tab { label: self.tr.t(key), href: e.href.clone(), selected: e.href == self.path, badge: String::new() })
            .collect();
        if rows.len() > 1 && rows.iter().any(|t| t.selected) { rows } else { Vec::new() }
    }

    pub fn messages_label(&self) -> String {
        self.tr.t("nav-messages")
    }

    pub fn install_label(&self) -> String {
        self.tr.t("school-install-action")
    }

    /// Marks the navigation entry of the page at `path` (the request's path).
    #[must_use]
    pub fn at(mut self, path: &str) -> Shell {
        nav::mark(&mut self.entries, path);
        nav::mark(&mut self.bar, path);
        self.path = path.trim_end_matches('/').to_string();
        let root = home_path(&self.slug, self.member.role);
        self.row_back = if places::is_row(self.member.role, &root, &self.path) {
            format!("{root}admin")
        } else if self.member.role == Role::FinanceOfficer && self.path.ends_with("/admin/settings/tuition") {
            // The finance officer has no «إدارة المدرسة»: the fee settings belong to the fee page (FR-008).
            format!("{root}finance/tuition")
        } else {
            String::new()
        };
        self.menu_note = self.path == root.trim_end_matches('/');
        self.with_tabs(None)
    }

    /// Names the page's tab when its address belongs to several (`office/calendar?tab=`).
    #[must_use]
    pub fn within(self, tab: &str) -> Shell {
        self.with_tabs(Some(tab))
    }

    fn facts(&self) -> places::Facts {
        places::Facts { chat: self.chat, suggestions: self.suggestions }
    }

    fn rebuild(&mut self, within: Option<&str>) {
        let menu = places::menu(&self.member, &self.slug, self.facts(), &self.path, within);
        self.nav = nav::view(&menu, &self.bar, self.tr);
    }

    fn with_tabs(mut self, within: Option<&str>) -> Shell {
        self.rebuild(within);
        let facts = self.facts();
        self.tabs = places::tabs(&self.member, &self.slug, facts, &self.path, within)
            .into_iter()
            .map(|(t, selected)| PlaceTab { id: t.id, label: self.tr.t(t.label), href: t.href, selected })
            .collect();
        // The counts answer only for the tabs on screen (049): each badge needs its place.
        if let Some(nav) = &mut self.nav
            && !self.tabs.is_empty()
        {
            let ids: Vec<&str> = self.tabs.iter().map(|t| t.id).collect();
            nav.counts_src = format!("{}?tabs={}", nav.counts_src, ids.join(","));
        }
        self
    }

    /// Whether the row is the Messages one, which phones still draw from [`Shell::message_tabs`].
    pub fn in_messages(&self) -> bool {
        !self.message_tabs().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_return_destination_is_a_path_of_this_school_only() {
        let ok = |p: &str| return_to(Some(p), "sidr");
        assert_eq!(ok("/s/sidr/director/registers/outstanding?from=2026-12-09&to=2026-12-16").unwrap().label_key, "return-late-registers");
        assert_eq!(ok("/director/office/today").unwrap().label_key, "return-today", "a school's own host has no /s/ prefix");
        assert_eq!(ok("/s/sidr/director/").unwrap().label_key, "return-home");
        assert_eq!(ok("/s/sidr/director/office/groups/7/timetable?week=2026-12-14").unwrap().label_key, "return-group-week");
        assert_eq!(ok("/s/sidr/director/students").unwrap().label_key, "action-back");
        for bad in [
            "https://evil.example/s/sidr/director/",
            "//evil.example/s/sidr/director/",
            "/\\evil.example",
            "/s/nour/director/office/today",
            "/s/sidrx/director/",
            "/s/sidr/stranger/x",
            "/s/sidr/director/%2f%2fevil",
            "/s/sidr/director/..%5c",
            "/s/sidr/director/../../admin",
            "/s/sidr/director/\nx",
            "/account",
            "javascript:alert(1)",
            "",
        ] {
            assert_eq!(ok(bad), None, "{bad}");
        }
        assert_eq!(return_to(None, "sidr"), None);
        let long = format!("/s/sidr/director/office/sessions?q={}", "ا".repeat(300));
        assert!(long.len() > RETURN_MAX && ok(&long).is_none(), "longer than 512 bytes is ignored");
    }

    #[test]
    fn a_link_carries_its_page_as_the_return() {
        let href = with_return("/s/sidr/director/sessions/5/register", "/s/sidr/director/registers/outstanding?from=2026-12-09&to=2026-12-16");
        assert!(href.starts_with("/s/sidr/director/sessions/5/register?ret=%2Fs%2Fsidr%2Fdirector%2Fregisters%2Foutstanding%3Ffrom%3D2026-12-09%26to%3D2026-12-16"), "{href}");
        assert_eq!(with_return("/a?x=1", "/b").as_str(), "/a?x=1&ret=%2Fb");
        assert_eq!(with_return("/a", &"x".repeat(600)), "/a", "too long to carry");
    }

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
    fn role_titles_agree_with_the_form_of_address() {
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        assert_eq!(role_title(tr, Role::Director, Some("f")), "المديرة");
        assert_eq!(role_title(tr, Role::Director, Some("m")), "المدير");
        assert_eq!(role_title(tr, Role::Director, None), "المدير", "unset reads masculine");
        assert_eq!(role_title(tr, Role::Teacher, Some("f")), "المعلّمة");
        for role in Role::ALL {
            for f in [Some("f"), None] {
                let t = role_title(tr, role, f);
                assert!(!t.contains("role-"), "{role:?} {f:?}: {t}");
            }
        }
    }

    #[test]
    fn a_home_path_names_the_school_and_the_role() {
        assert_eq!(home_path("sidr", Role::Teacher), "/s/sidr/teacher/");
        assert_eq!(home_path("nour", Role::FinanceOfficer), "/s/nour/finance_officer/");
    }
}
