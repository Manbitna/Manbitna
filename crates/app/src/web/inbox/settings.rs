use askama::Template;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::inbox::{self, AudienceOptions};
use i18n::Translator;
use uuid::Uuid;

use crate::inbox::problem;
use crate::web::{no_store, render, see_other, students::common::chrome};
use crate::{
    Config,
    auth::Auth,
    forms::Form,
    http::{Db, Problem, ProblemCode, uuid_v7},
    layout::Layout,
    page::Shell,
    ui::{HeaderAction, Tab},
};

use super::{BASE, Choice, base, command};

pub(super) fn routes() -> Router<Config> {
    Router::new().route(&format!("{BASE}/settings"), get(settings).post(save))
}

struct Duty {
    field: &'static str,
    label: String,
    choices: Vec<Choice>,
}

#[derive(Template)]
#[template(path = "inbox/settings.html")]
struct SettingsPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    no_actions: Vec<HeaderAction>,
    tabs: Vec<Tab>,
    title: String,
    back: String,
    action: String,
    command: Uuid,
    duties: Vec<Duty>,
    student_ages: String,
    sender_corrections: bool,
}

async fn settings(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let s = inbox::get_settings(&req)
        .await
        .map_err(|e| problem(&auth, e))?;
    let title = crate::page::translator_for_actor(&req.actor).t("inbox-settings");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let staff = if let AudienceOptions::Staff(rows) = inbox::options(&req, true, None, i64::MAX)
        .await
        .map_err(|e| problem(&auth, e))?
    {
        rows.into_iter()
            .filter(|r| matches!(r.role.as_str(), "director" | "administrator"))
            .collect()
    } else {
        Vec::new()
    };
    let duties = [
        ("office_primary", "inbox-office-primary", s.office_primary),
        ("office_backup", "inbox-office-backup", s.office_backup),
        ("urgent_primary", "inbox-urgent-primary", s.urgent_primary),
        ("urgent_backup", "inbox-urgent-backup", s.urgent_backup),
    ]
    .into_iter()
    .map(|(field, label, selected)| Duty {
        field,
        label: tr.t(label),
        choices: staff
            .iter()
            .map(|row| Choice {
                value: row.membership_id.to_string(),
                label: row.label.clone(),
                checked: selected == Some(row.membership_id),
            })
            .collect(),
    })
    .collect();
    let ages = s
        .student_question_ages
        .iter()
        .map(|(first, last)| format!("{first}-{last}"))
        .collect::<Vec<_>>()
        .join(", ");
    let back = base(&req.actor);
    let page = SettingsPage {
        layout,
        tr,
        shell,
        no_actions: vec![],
        tabs: super::tabs(&req.actor, tr, "settings"),
        title,
        action: format!("{back}/settings"),
        back,
        command: uuid_v7((cfg.now_ms)()),
        duties,
        student_ages: arabic::digits::localise_digits(&ages, tr.digits),
        sender_corrections: s.sender_corrections,
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

fn ages(text: &str) -> Option<Vec<(i32, i32)>> {
    if text.trim().is_empty() {
        return Some(Vec::new());
    }
    let ascii: String = text
        .chars()
        .map(|ch| arabic::digits::fold_digit(ch).unwrap_or(ch))
        .collect();
    ascii
        .split([',', '،'])
        .map(|band| {
            let (first, last) = band.split_once('-')?;
            Some((first.trim().parse().ok()?, last.trim().parse().ok()?))
        })
        .collect()
}

async fn save(auth: Auth, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let invalid = || auth.problem(ProblemCode::ValidationFailed);
    let duty = |field| {
        form.optional(field)
            .map(|id| Uuid::parse_str(&id).map_err(|_| invalid()))
            .transpose()
    };
    let s = inbox::Settings {
        office_primary: duty("office_primary")?,
        office_backup: duty("office_backup")?,
        urgent_primary: duty("urgent_primary")?,
        urgent_backup: duty("urgent_backup")?,
        student_question_ages: ages(&form.text("student_ages")).ok_or_else(invalid)?,
        sender_corrections: form.get("sender_corrections").is_some(),
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    inbox::set_settings(&req, &s, command(&form, &auth)?)
        .await
        .map_err(|e| problem(&auth, e))?;
    let path = format!("{}/settings", base(&req.actor));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(see_other(&path)))
}
