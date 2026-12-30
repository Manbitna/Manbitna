//! The finance pages of feature 006 (`contracts/web-routes.md`): tuition follow-up, charges, fee
//! schedules, generation and reconciliation, under `/s/{slug}/{role}/finance/tuition`. Teacher pay
//! stays in [`super::areas`].
//!
//! Every page calls [`guard`] with its `domain::Action` (`ViewTuition` to read, `RecordTuition`,
//! `AdjustCharges`, `ApproveAboveLimit` or `ManageTuitionSettings` to write) after `Auth::begin`, so
//! a revoked `tuition` grant closes the pages at once. Row-level security narrows every read behind it.

pub mod charges;
pub mod follow_up;
pub mod generate;
pub mod payer_list;
pub mod payers;
pub mod receipts;
pub mod reconciliation;
pub mod schedules;
pub mod settings;

use axum::Router;
use db::context::{Actor, Request};
use domain::Action;
use i18n::Translator;

use crate::Config;
use crate::auth::Auth;
use crate::http::{Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, layout_for_actor, may, translator_for_actor};
use crate::render::amount_text;
use crate::school_host::school_path;
use crate::ui::HeaderAction;

/// 403 unless the actor's role and grants allow `action` (re-read from the database by `Auth::begin`).
pub(crate) fn guard(auth: &Auth, actor: &Actor, action: Action) -> Result<(), Problem> {
    if may(actor, action) { Ok(()) } else { Err(auth.problem(ProblemCode::Forbidden)) }
}

/// The finance sub-navigation: the path below [`base`] and its label.
pub const SUB_NAV: [(&str, &str, &str); 3] = [
    ("followup", "", "tuition-followup-title"),
    ("schedules", "/schedules", "tuition-schedules-title"),
    ("reconciliation", "/reconciliation", "tuition-reconciliation-title"),
];

pub fn routes() -> Router<Config> {
    Router::new()
        .merge(follow_up::routes())
        .merge(reconciliation::routes())
        .merge(charges::routes())
        .merge(payer_list::routes())
        .merge(payers::routes())
        .merge(receipts::routes())
        .merge(schedules::routes())
        .merge(generate::routes())
        .merge(settings::routes())
}

/// `/s/{slug}/{role}/finance/tuition`.
pub(crate) fn base(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/finance/tuition", actor.role.as_str()))
}

/// Amounts in the school's currency: shown and typed.
#[derive(Clone, Copy)]
pub(crate) struct Money<'a> {
    pub minor_units: u8,
    actor: &'a Actor,
    tr: Translator,
}

impl<'a> Money<'a> {
    pub fn of(actor: &'a Actor, tr: Translator) -> Self {
        Money { minor_units: actor.school.currency_minor_units.try_into().unwrap_or(2), actor, tr }
    }

    pub fn show(&self, minor: i64) -> String {
        amount_text(minor, self.minor_units, self.tr.digits, &self.actor.school.currency, &self.tr)
    }

    /// A minor amount as the form shows it back for editing (`12000.50`).
    pub fn input(&self, minor: i64) -> String {
        if self.minor_units == 0 {
            return minor.to_string();
        }
        let scale = 10_i64.pow(self.minor_units.into());
        format!("{}.{:0w$}", minor / scale, minor % scale, w = usize::from(self.minor_units))
    }
}

/// What every finance page puts above its content.
pub(crate) struct Frame {
    pub tr: Translator,
    pub title: String,
    pub actions: Vec<HeaderAction>,
    pub notice: Option<String>,
    pub problem: Option<String>,
    pub close_label: String,
    pub back_href: String,
    pub back_label: String,
}

/// The frame of a finance page titled `title_key`. A page below one of the entry's tabs gets a back link to `back`
/// instead of the tab row, and no header actions: they would leave a form and lose what was typed.
pub(crate) async fn frame(req: &Request<'_>, auth: &Auth, title_key: &str, _tab: &str, back: Option<String>) -> Result<(Layout, Shell, Frame), Problem> {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
    let b = base(actor);
    let mut actions = Vec::new();
    if back.is_none() && may(actor, Action::RecordTuition) {
        actions.push(HeaderAction { icon: "banknote".into(), label: tr.t("tuition-record-payment"), href: format!("{b}/payers") });
        actions.push(HeaderAction { icon: "plus".into(), label: tr.t("tuition-new-charge-title"), href: format!("{b}/charges/new") });
        actions.push(HeaderAction { icon: "calendar".into(), label: tr.t("tuition-generate-title"), href: format!("{b}/generate") });
    }
    // The approval limit lives under the school administration tabs; the finance officer reaches it here.
    if back.is_none() && may(actor, Action::ManageTuitionSettings) {
        let href = school_path(&actor.school.slug, format_args!("/{}/admin/settings/tuition", actor.role.as_str()));
        actions.push(HeaderAction { icon: "settings".into(), label: tr.t("tuition-settings-title"), href });
    }
    let layout = layout_for_actor(actor, tr, tr.t(title_key));
    let shell = Shell::new(actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path);
    Ok((layout, shell, Frame {
        title: tr.t(title_key),
        actions,
        notice: None,
        problem: None,
        close_label: tr.t("action-close"),
        back_label: if back.is_some() { tr.t("area-back") } else { String::new() },
        back_href: back.unwrap_or_default(),
        tr,
    }))
}

/// «نوفمبر 2026».
pub(crate) fn month_text(fmt: &crate::render::SchoolFormat, d: chrono::NaiveDate) -> String {
    format!("{} {}", fmt.month_name(chrono::Datelike::month(&d)), fmt.digits(&chrono::Datelike::year(&d).to_string()))
}

/// The month input's value (`2026-10`) of a month's first day.
pub(crate) fn month_value(d: chrono::NaiveDate) -> String {
    d.format("%Y-%m").to_string()
}

/// A month typed as `2026-10` (the `<input type="month">` value).
pub(crate) fn parse_month(s: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(&format!("{}-01", s.trim()), "%Y-%m-%d").ok()
}
