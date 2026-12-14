//! Tabs for people, permissions and the audit trail.

use db::context::Actor;
use domain::Action;
use i18n::Translator;

use crate::school_host::school_path;
use crate::page::may;
use crate::ui::Tab;

/// The people and permissions tabs the actor may open, with `current` selected.
pub fn tabs(actor: &Actor, tr: Translator, current: &str) -> Vec<Tab> {
    let base = school_path(&actor.school.slug, format_args!("/{}/admin", actor.role.as_str()));
    [
        ("people", "admin-nav-people", Action::ViewPeople),
        ("grants", "admin-nav-grants", Action::ManageGrants),
        ("audit", "admin-nav-audit", Action::ViewAudit),
    ]
    .into_iter()
    .filter(|(_, _, action)| may(actor, *action))
    .map(|(id, key, _)| Tab {
        label: tr.t(key),
        href: format!("{base}/{id}"),
        selected: id == current,
        badge: String::new(),
    })
    .collect()
}
