//! The bar every page wears under an operator access (feature 053). `page::layout_for_actor` puts it
//! in `Layout::banner`, so no page can leave it out.

use askama::Template;
use db::context::{Actor, OperatorBehind};
use db::operator_access::Level;
use i18n::{Args, Translator};

use crate::page::display_name_for;
use crate::render::SchoolFormat;

#[derive(Template)]
#[template(path = "support/_bar.html")]
struct Bar {
    label: String,
    detail: String,
    switch: String,
    end: String,
    access_id: uuid::Uuid,
}

pub fn html(actor: &Actor, access: OperatorBehind, tr: Translator) -> String {
    let format = SchoolFormat::new(&actor.school, tr);
    let level = tr.t(match access.level {
        Level::Read => "support-level-read",
        Level::Act => "support-level-act",
    });
    let name = display_name_for(tr.lang, actor.person_name_ar.as_deref(), actor.person_name_latin.as_deref());
    let since = format.digits(&format!("{} {}", format.date(access.since.date()), access.since.format("%H:%M")));
    let args = Args::new().str("name", name).str("level", level).str("since", since);
    Bar {
        label: tr.t("support-bar-label"),
        detail: tr.t_args(if access.impersonating { "support-bar-as" } else { "support-bar-support" }, &args),
        switch: tr.t("support-bar-switch"),
        end: tr.t("support-bar-end"),
        access_id: access.access_id,
    }
    .render()
    .unwrap_or_default()
}
