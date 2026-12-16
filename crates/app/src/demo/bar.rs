//! The demo bar (feature 010 T017; research R12; contracts/web-routes.md "The demo bar").
//!
//! A full-width band above the school header of every signed-in page in a demo build, with the school's
//! palette left untouched. It says "demo school" and warns not to type real data, offers a select of
//! the personas that posts to `/demo/role`, and a start-over button that opens the confirmation dialog
//! (#35) before posting to `/demo/start-over`. On phones the actions move into a menu, and it is hidden
//! in print (`static/css/demo.css`, linked by the base layout in demo builds only).
//!
//! In a demo deployment every signed-in account is a persona, so the bar needs no query: the current
//! persona is read from the account's address (`persona.<n>.<copy>@demo.manbitna.invalid`) and the
//! words are Fluent messages. `layouts/app.html` prints the bar through `Layout::banner`, which
//! `page::layout_for_actor` fills in demo builds only, so a build without the feature has no bar code.

use askama::Template;
use db::context::Actor;
use i18n::Translator;

use super::{PERSONAS, persona_of_email, try_list};

struct TryView {
    title: String,
    href: String,
}

struct OptionView {
    key: &'static str,
    label: String,
    selected: bool,
}

#[derive(Template)]
#[template(path = "demo/_bar.html")]
struct Bar {
    label: String,
    warning: String,
    role_label: String,
    go_label: String,
    menu_label: String,
    close_label: String,
    start_over: String,
    mailbox_label: String,
    dialog_title: String,
    dialog_body: String,
    dialog_confirm: String,
    dialog_cancel: String,
    options: Vec<OptionView>,
    try_label: String,
    tries: Vec<TryView>,
    persona: String,
    lang: &'static str,
}

/// The bar for the signed-in actor, as HTML ready for the layout. Empty if it cannot be rendered.
pub fn html(actor: &Actor, tr: Translator) -> String {
    let persona = persona_of_email(&actor.account_email);
    let bar = Bar {
        label: tr.t("demo-bar-label"),
        warning: tr.t("demo-bar-warning"),
        role_label: tr.t("demo-bar-role"),
        go_label: tr.t("demo-bar-role-go"),
        menu_label: tr.t("demo-bar-menu"),
        close_label: tr.t("action-close"),
        start_over: tr.t("demo-bar-start-over"),
        mailbox_label: tr.t("demo-bar-mailbox"),
        dialog_title: tr.t("demo-start-over-title"),
        dialog_body: tr.t("demo-start-over-body"),
        dialog_confirm: tr.t("demo-start-over-confirm"),
        dialog_cancel: tr.t("action-cancel"),
        options: PERSONAS
            .iter()
            .map(|key| OptionView {
                key,
                label: tr.t(&format!("demo-persona-{key}")),
                selected: Some(*key) == persona,
            })
            .collect(),
        try_label: tr.t("demo-try-bar"),
        tries: persona
            .map(|key| {
                try_list::for_persona(key)
                    .iter()
                    .map(|s| TryView {
                        title: try_list::title(tr, s),
                        href: try_list::href(&actor.school.slug, actor.role, s),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        persona: persona.unwrap_or_default().to_string(),
        lang: tr.lang.code(),
    };
    bar.render().unwrap_or_default()
}
