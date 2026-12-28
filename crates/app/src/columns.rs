//! 056: which columns a person keeps on one list, on this device. The choice lives in a cookie the
//! list's own address receives, so the server draws the table and the document with it. A choice can
//! only remove columns the request may already show (FR-008).

use axum::body::Bytes;
use axum::http::{HeaderMap, header};
use axum::response::Response;
use axum::routing::post;
use axum::{Extension, Router};
use db::context::Actor;

use crate::auth::Auth;
use crate::data_view::{DataView, FieldKind, ListState, Row};
use crate::forms::Form;
use crate::http::{Db, Problem};
use crate::Config;

/// The saved choices of one request: `name` a shown column, `-name` a hidden one, `.` between them.
/// Empty is the recommendation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    pub wide: String,
    pub compact: String,
}

/// One row of the picker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub key: String,
    pub label: String,
    pub fixed: bool,
    pub recommended: bool,
    pub wide: bool,
    pub compact: bool,
    /// The first result's value, for the sample.
    pub sample: String,
}

impl Field {
    /// Whether the field is checked in the picker of one layout.
    pub fn on(&self, layout: &&str) -> bool {
        if *layout == "is-compact" { self.compact } else { self.wide }
    }
}

/// The name of the cookie of one list, layout, membership and role.
pub fn cookie_name(list: &str, compact: bool, actor: &Actor) -> String {
    format!("dvf_{list}_{}_{}_{}", if compact { "c" } else { "w" }, actor.membership_id.simple(), actor.role.as_str())
}

impl Choice {
    pub fn of(headers: &HeaderMap, list: &str, actor: &Actor) -> Self {
        let read = |compact| {
            let name = cookie_name(list, compact, actor);
            headers
                .get_all(header::COOKIE)
                .iter()
                .filter_map(|v| v.to_str().ok())
                .flat_map(|v| v.split(';'))
                .find_map(|pair| pair.trim().strip_prefix(name.as_str())?.strip_prefix('='))
                .unwrap_or_default()
                .to_string()
        };
        Self { wide: read(false), compact: read(true) }
    }

    /// Whether the person picked this column for the document or the table.
    pub fn picked(&self, key: &str) -> bool {
        self.wide.split('.').any(|k| k == key)
    }

    /// The choice of a print: the extra columns an app names, else the cookie of the layout that asked. A
    /// phone layout changes only the insurance of a standard document (FR-016).
    pub fn printing(headers: &HeaderMap, form: &Form, list: &str, actor: &Actor) -> Self {
        let named = form.text("columns");
        if !named.is_empty() {
            // A phone names only what it adds to the standard document.
            return Self { wide: named.replace(',', "."), compact: String::new() };
        }
        let saved = Self::of(headers, list, actor);
        if form.text("layout") != "compact" {
            return saved;
        }
        let insured = saved.compact.split('.').any(|k| k == "insurance");
        Self { wide: if insured { "insurance".to_string() } else { String::new() }, compact: String::new() }
    }
}

fn shown(saved: &str, key: &str, kind: FieldKind) -> bool {
    match kind {
        FieldKind::Fixed => true,
        _ if saved.split('.').any(|k| k == key) => true,
        _ if saved.split('.').any(|k| k.strip_prefix('-') == Some(key)) => false,
        kind => kind == FieldKind::Recommended,
    }
}

fn text_of(row: &Row, at: usize) -> String {
    row.cells.get(at).map(|c| if c.chip_kind.is_empty() { c.text.clone() } else { c.chip_label.clone() }).unwrap_or_default()
}

impl DataView {
    /// Keeps the chosen columns of the first table and describes all of them to the picker. A list
    /// whose columns are all fixed has no picker.
    pub(crate) fn choose(&mut self, state: &ListState) {
        if !self.fields.is_empty() || self.columns.iter().all(|c| c.kind == FieldKind::Fixed) {
            return;
        }
        let first = self.rows.first();
        self.fields = self
            .columns
            .iter()
            .enumerate()
            .map(|(at, c)| Field {
                key: c.key.clone(),
                label: c.column.label.clone(),
                fixed: c.kind == FieldKind::Fixed,
                recommended: c.kind == FieldKind::Recommended,
                wide: shown(&state.choice.wide, &c.key, c.kind),
                compact: shown(&state.choice.compact, &c.key, c.kind),
                sample: first.map(|r| text_of(r, at)).unwrap_or_default(),
            })
            .collect();
        // A phone row joins the chosen details under the name; without a choice it reads as it did.
        if !state.choice.compact.is_empty() {
            let details: Vec<usize> = (1..self.columns.len()).filter(|at| !self.columns[*at].trail && self.fields[*at].compact).collect();
            for row in &mut self.rows {
                row.second = details.iter().map(|at| text_of(row, *at)).filter(|t| !matches!(t.as_str(), "" | "–")).collect::<Vec<_>>().join(" · ");
            }
        }
        // A phone row draws one cell of its own, the trailing one, so the narrow choice keeps it too.
        let keep: Vec<bool> = self.fields.iter().zip(&self.columns).map(|(f, c)| f.wide || (c.trail && f.compact)).collect();
        for (c, f) in self.columns.iter_mut().zip(&self.fields).filter(|(c, f)| c.trail && f.wide != f.compact) {
            c.only = if f.wide { "dv-no-phone" } else { "dv-no-wide" };
        }
        for row in &mut self.rows {
            let mut at = 0;
            row.cells.retain(|_| {
                at += 1;
                keep.get(at - 1).copied().unwrap_or(true)
            });
        }
        let mut at = 0;
        self.columns.retain(|_| {
            at += 1;
            keep[at - 1]
        });
    }

    /// Whether a choice differs from the recommendation: the button is tinted.
    pub fn chose(&self) -> bool {
        self.fields.iter().any(|f| !f.fixed && (f.wide != f.recommended || f.compact != f.recommended))
    }
}

/// The cookie a picker form asks for; `None` when it says nothing usable.
pub fn saved_value(form: &Form) -> Option<String> {
    let plain = |k: &str| !k.is_empty() && k.len() <= 32 && k.chars().all(|c| c.is_ascii_lowercase() || c == '_');
    let known: Vec<&str> = form.all("known").into_iter().filter(|k| plain(k)).take(32).collect();
    if known.is_empty() {
        return None;
    }
    let (checked, recommended) = (form.all("col"), form.all("rec"));
    if form.text("reset") == "1" || known.iter().all(|k| checked.contains(k) == recommended.contains(k)) {
        return Some(String::new());
    }
    Some(known.iter().map(|k| if checked.contains(k) { (*k).to_string() } else { format!("-{k}") }).collect::<Vec<_>>().join("."))
}

/// The lists with a picker.
pub fn routes() -> Router<Config> {
    ["students", "office/staff", "admin/employees", "admin/people"]
        .iter()
        .fold(Router::new(), |router, list| router.route(&format!("/s/{{slug}}/{{role}}/{list}/columns"), post(save)))
}

/// Keeps one list's choice for this device and returns to the list. Nothing is stored here: what the
/// cookie names is checked against the columns of each request.
async fn save(auth: Auth, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let form = Form::parse(&body);
    let base = auth.path.strip_suffix("/columns").unwrap_or(&auth.path).to_string();
    let list = form.text("list");
    // Only an address of this list, so the form cannot send anyone elsewhere.
    let back = Some(form.text("back")).filter(|b| b.strip_prefix(base.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('?'))).unwrap_or_else(|| base.clone());
    let plain = !list.is_empty() && list.len() <= 32 && list.chars().all(|c| c.is_ascii_lowercase() || c == '-' || c == '_');
    let Some(value) = saved_value(&form).filter(|_| plain) else {
        return Ok(crate::web::see_other(&back));
    };
    let name = cookie_name(&list, form.text("layout") == "compact", &req.actor);
    let age = if value.is_empty() { 0 } else { 31_536_000 };
    let cookie = format!("{name}={value}; HttpOnly; Secure; SameSite=Lax; Path={base}; Max-Age={age}");
    Ok(crate::web::see_other_with_cookie(&back, &cookie))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_keeps_fixed_and_follows_the_recommendation_for_the_unknown() {
        assert!(shown("-name", "name", FieldKind::Fixed));
        assert!(!shown("-group", "group", FieldKind::Recommended));
        assert!(shown("number", "number", FieldKind::Additional));
        assert!(shown("-group", "guardian", FieldKind::Recommended) && !shown("zzz", "number", FieldKind::Additional));
        let form = |body: &str| Form::parse(body.as_bytes());
        assert_eq!(saved_value(&form("known=group&known=number&rec=group&col=group")).as_deref(), Some(""));
        assert_eq!(saved_value(&form("known=group&known=number&rec=group&col=number")).as_deref(), Some("-group.number"));
        assert_eq!(saved_value(&form("known=group&rec=group&reset=1")).as_deref(), Some(""));
        assert_eq!(saved_value(&form("known=%3Bpath")), None);
    }
}
