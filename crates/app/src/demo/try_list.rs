//! Things to try (feature 010 T048; US6; research R12): a short list for each persona, shown on the
//! entrance and in the demo bar's menu. Each suggestion opens the page where the action can be done.
//!
//! The table lists **shipped pages only**: a feature adds its suggestions when it ships (the entry
//! of a page that does not exist yet would be a link to a 404). A test signs in as each persona in a
//! fresh copy and checks that every suggestion answers 200 (`crates/app/tests/demo.rs`, V17).
//!
//! A suggestion is a Fluent message (`demo-try-<id>`) and a path after the persona's role, so the
//! link is built from the persona's school slug and role: `/s/{slug}/{role}/{path}`.

use domain::Role;
use i18n::Translator;

/// One suggestion: its Fluent id (`demo-try-<id>`) and the page it opens, after `/s/{slug}/{role}/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub id: &'static str,
    pub path: &'static str,
}

const fn s(id: &'static str, path: &'static str) -> Suggestion {
    Suggestion { id, path }
}

const DIRECTOR: &[Suggestion] = &[
    s("today", "office/today"),
    s("enrol", "students/new"),
    s("import", "students/import"),
    s("groups", "office/groups"),
    s("timetable", "office/timetables"),
    s("invite", "admin/people"),
    s("audit", "admin/audit"),
];

const ADMINISTRATOR: &[Suggestion] = &[
    s("today", "office/today"),
    s("enrol", "students/new"),
    s("import", "students/import"),
    s("duplicates", "students/duplicates"),
    s("groups", "office/groups"),
];

const FINANCE_OFFICER: &[Suggestion] =
    &[s("tuition", "finance/tuition"), s("students", "students")];

const TEACHER: &[Suggestion] = &[
    s("my-week", "schedule"),
    s("my-groups", "groups"),
    s("my-record", "me"),
];

const GUARDIAN: &[Suggestion] = &[s("home-children", "")];

const STUDENT: &[Suggestion] = &[s("my-week", "schedule"), s("profile", "profile")];

/// The suggestions of a persona (`demo_personas.key`); none for an unknown key.
pub fn for_persona(persona: &str) -> &'static [Suggestion] {
    match persona {
        "director" => DIRECTOR,
        "administrator" => ADMINISTRATOR,
        "finance_officer" => FINANCE_OFFICER,
        "teacher" => TEACHER,
        "guardian" => GUARDIAN,
        "student" | "adult_learner" => STUDENT,
        _ => &[],
    }
}

/// The role a persona signs in with (`demo_personas.membership_id` points at a membership of it).
pub fn role_of(persona: &str) -> Option<Role> {
    match persona {
        "director" => Some(Role::Director),
        "administrator" => Some(Role::Administrator),
        "finance_officer" => Some(Role::FinanceOfficer),
        "teacher" => Some(Role::Teacher),
        "guardian" => Some(Role::Guardian),
        "student" | "adult_learner" => Some(Role::Student),
        _ => None,
    }
}

/// The page of a suggestion in a copy: `/s/{slug}/{role}/{path}`.
pub fn href(slug: &str, role: Role, suggestion: &Suggestion) -> String {
    format!("/s/{slug}/{}/{}", role.as_str(), suggestion.path)
}

/// The same path with the school's slug left as `{slug}`, for the API (the Android app knows the slug
/// of the copy it entered from the home it is sent to).
pub fn template_path(persona: &str, suggestion: &Suggestion) -> String {
    let role = role_of(persona).map_or("", |r| r.as_str());
    format!("/s/{{slug}}/{role}/{}", suggestion.path)
}

/// The suggestion's title in the reader's language.
pub fn title(tr: Translator, suggestion: &Suggestion) -> String {
    tr.t(&format!("demo-try-{}", suggestion.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::PERSONAS;
    use i18n::Lang;

    #[test]
    fn every_persona_has_suggestions_and_every_title_is_a_message_in_each_language() {
        for persona in PERSONAS {
            let list = for_persona(persona);
            assert!(!list.is_empty(), "{persona} has nothing to try");
            assert!(role_of(persona).is_some(), "{persona} has no role");
            for lang in [Lang::Ar, Lang::Fr, Lang::En] {
                let tr = Translator::new(lang, arabic::DigitSystem::Latn);
                for suggestion in list {
                    let key = format!("demo-try-{}", suggestion.id);
                    assert_ne!(
                        title(tr, suggestion),
                        key,
                        "{persona}/{} has no {lang:?} title",
                        suggestion.id
                    );
                }
            }
        }
        assert!(for_persona("nobody").is_empty());
    }

    #[test]
    fn a_suggestion_opens_a_page_of_the_persons_role_in_the_copy() {
        assert_eq!(
            href("demo-1a2b3c4d", Role::Director, &s("enrol", "students/new")),
            "/s/demo-1a2b3c4d/director/students/new"
        );
        assert_eq!(
            href("x", Role::Guardian, &s("home-children", "")),
            "/s/x/guardian/"
        );
        assert_eq!(
            template_path("adult_learner", &s("profile", "profile")),
            "/s/{slug}/student/profile"
        );
    }
}
