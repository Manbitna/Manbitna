//! The office home summary and global search for the apps (012 FR-052 to FR-054; contracts/openapi.yaml
//! of 012). The page and this payload are built from the same pieces: `db::homes::office` reads
//! every block in one statement, [`crate::homes::OfficeAccess::of`] decides what the viewer may see,
//! [`crate::homes::decision_rows`] decides which decisions exist, in which order and which one is
//! filled. This module only shapes JSON; a block the viewer may not see is left out, never zeroed.

use axum::Extension;
use axum::Router;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use db::context::Actor;
use db::homes::OfficeHome;
use db::tuition::reads;
use domain::{Action, Role};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::reply;
use crate::auth::Auth;
use crate::homes::{AttentionCard, AttentionProviders, OfficeAccess, decision_rows, info_ids, quote};
use crate::http::{Db, Problem, ProblemCode};
use crate::page::may;
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::search::{Detail, Kind};
use crate::web::attendance_ui::{now_utc, school_today};

/// How often a visible home asks again (FR-047).
const REFRESH_SECONDS: u32 = 300;
/// Labels of finished groups named in the timeline.
const DONE_GROUPS_SHOWN: usize = 3;

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/api/v1/m/{membershipId}/home/summary", get(summary))
        .route("/api/v1/m/{membershipId}/search", get(search))
        .route("/api/v1/m/{membershipId}/spotlight", get(spotlight))
}

/// The fee block's data: the same two reads as the web finance block.
pub struct Fees {
    pub summary: reads::Summary,
    pub payments: reads::HomePayments,
}

/// openapi `Attention`: the cards as they are ordered, or `null` when there is none (a teacher, a
/// finance officer, or nothing needs attention). The web block shows the same cards in the same order.
fn attention_json(cards: &[AttentionCard]) -> Value {
    if cards.is_empty() {
        return Value::Null;
    }
    let cards: Vec<Value> = cards
        .iter()
        .map(|c| {
            json!({
                "id": c.id, "kind": c.kind, "word": c.word, "title": c.title, "status": c.status,
                "action": { "label": c.action.label, "route": c.action.route, "id": c.action.id, "presentation": c.action.presentation.as_str() },
                "urgent": c.urgent, "escalated": c.escalated, "since": c.since.to_rfc3339(),
            })
        })
        .collect();
    json!({ "cards": cards })
}

/// A destination: the screen both apps offer, its ids and filters, and the same page on the web.
fn target(screen: &str, id: Option<Uuid>, query: &[(&str, String)], web_path: String) -> Value {
    json!({
        "screen": screen,
        "id": id,
        "query": query.iter().map(|(k, v)| ((*k).to_string(), json!(v))).collect::<serde_json::Map<_, _>>(),
        "webPath": web_path,
    })
}

/// openapi `HomeSummary`. Pure: the caller read `data`, `fees` and the viewer's `attention` cards and holds the
/// viewer's `access`.
#[allow(clippy::too_many_arguments)]
pub fn summary_json(
    actor: &Actor,
    data: &OfficeHome,
    access: OfficeAccess,
    fees: Option<&Fees>,
    today: NaiveDate,
    now: DateTime<Utc>,
    fmt: &SchoolFormat,
    attention: &[AttentionCard],
) -> Value {
    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let hhmm = |t: DateTime<Utc>| fmt.local(t).format("%H:%M").to_string();
    let mut out = json!({
        "role": actor.role.as_str(),
        "date": today.to_string(),
        "weekday": today.weekday().number_from_monday(),
        "now": hhmm(now),
        "refreshSeconds": REFRESH_SECONDS,
    });
    let o = out.as_object_mut().expect("object");

    let mut quick = Vec::new();
    if access.enrolment {
        quick.push(json!({ "id": "enrol_student", "variant": "secondary", "target": target("enrol_student", None, &[], format!("{root}/students/new")) }));
    }
    if access.inbox {
        quick.push(json!({ "id": "new_notice", "variant": "primary", "target": target("inbox_drafts", None, &[], format!("{root}/inbox/drafts")) }));
    }
    o.insert("quickActions".into(), json!(quick));
    // The viewer's cards came from `AttentionProviders::collect`; the key is always there, `null` when empty.
    o.insert("attention".into(), attention_json(attention));

    if access.decisions_shown() {
        let mut rows = decision_rows(data, access);
        // Its own field, not a new `Decision.id`: an installed iPhone app would no longer read the summary.
        rows.retain(|row| {
            if row.id == "absent" {
                o.insert("absentToContact".into(), json!(row.count));
            }
            row.id != "absent"
        });
        let calm = rows.is_empty() && !o.contains_key("absentToContact") && attention.is_empty();
        let items: Vec<Value> = rows
            .into_iter()
            .map(|row| {
                let mut d = json!({ "id": row.id, "count": row.count, "tone": if row.late { "overdue" } else { "waiting" }, "primary": row.primary });
                let m = d.as_object_mut().expect("object");
                match row.id {
                    "uncovered" => {
                        m.insert("action".into(), target("cover_desk", None, &[], format!("{root}/cover")));
                        m.insert("first".into(), json!(data.first_uncovered.as_ref().map(|s| json!({ "groupName": s.group, "start": s.start, "end": s.end }))));
                    }
                    "registers" => {
                        let (from, to) = (today - chrono::Duration::days(6), today + chrono::Duration::days(1));
                        m.insert(
                            "action".into(),
                            target("outstanding_registers", None, &[("from", from.to_string()), ("to", to.to_string())], format!("{root}/registers/outstanding?from={from}&to={to}")),
                        );
                        m.insert(
                            "oldest".into(),
                            json!(data.oldest_outstanding.as_ref().map(|o| json!({
                                "sessionId": o.session_id, "groupName": o.group, "date": o.date.to_string(), "start": o.start, "end": o.end,
                            }))),
                        );
                        m.insert("remindSessionId".into(), json!(data.oldest_outstanding.as_ref().map(|o| o.session_id)));
                    }
                    _ => {
                        m.insert("action".into(), target("students", None, &[("status", "applicant".into())], format!("{root}/students")));
                        m.insert("names".into(), json!(data.applicant_names));
                        m.insert("unverifiedGuardians".into(), json!(data.applicants_unverified));
                    }
                }
                d
            })
            .collect();
        o.insert("decisions".into(), json!({ "items": items, "calm": calm }));
    }
    if access.cover {
        o.insert("uncoveredNone".into(), json!(data.uncovered == 0));
    }

    let info: Vec<Value> = info_ids(data, access)
        .into_iter()
        .filter_map(|id| match id {
            "notice" => data.reach.as_ref().map(|r| {
                json!({
                    "id": "notice", "noticeId": r.notice_id, "families": r.families, "opened": r.opened, "unread": r.families - r.opened,
                    "action": target("notice_recipients", Some(r.notice_id), &[], format!("{root}/inbox/notices/{}/recipients", r.notice_id)),
                })
            }),
            _ => data.contracts.first().map(|c| {
                json!({
                    "id": "contracts", "firstName": c.name, "firstEndsOn": c.ends_on.to_string(), "total": data.contracts_total,
                    "windowDays": db::homes::CONTRACTS_WINDOW_DAYS,
                    "action": target("staff_directory", None, &[("contractsEnding", db::homes::CONTRACTS_WINDOW_DAYS.to_string())], format!("{root}/office/staff")),
                })
            }),
        })
        .collect();
    if access.inbox || access.staff {
        o.insert("info".into(), json!(info));
    }

    if access.registers {
        let m = &data.marks;
        o.insert(
            "attendance".into(),
            json!({
                "present": m.present, "late": m.late, "absent": m.absent, "excused": m.excused, "marked": m.marked(), "expected": m.expected,
                "detailsTarget": target("office_today", None, &[], format!("{root}/office/today")),
                "absentTarget": target("absent_today", None, &[], format!("{root}/attendance/absent")),
            }),
        );
    }
    if access.groups {
        o.insert(
            "timeline".into(),
            json!({
                "now": hhmm(now),
                "done": data.done,
                "doneGroups": data.done_groups.iter().take(DONE_GROUPS_SHOWN).collect::<Vec<_>>(),
                "upcoming": data.upcoming.iter().map(|s| json!({
                    "start": s.start, "end": s.end, "groupName": s.group, "room": s.room, "teacherName": s.teacher,
                })).collect::<Vec<_>>(),
                "upcomingTotal": data.upcoming_total,
                "target": target("office_today", None, &[], format!("{root}/office/today")),
            }),
        );
        if data.groups_total > 0 {
            o.insert(
                "groups".into(),
                json!({
                    "total": data.groups_total,
                    "tiles": data.groups.iter().map(|g| json!({
                        "id": g.id, "label": g.label, "teacherName": g.teacher, "enrolled": g.enrolled,
                        "capacity": g.capacity.filter(|c| *c > 0),
                        "full": g.capacity.is_some_and(|c| c > 0 && g.enrolled >= c),
                        "target": target("group", Some(g.id), &[], format!("{root}/office/groups/{}", g.id)),
                    })).collect::<Vec<_>>(),
                    "seatsTaken": data.seats_taken, "seatsTotal": data.seats_total, "groupsFull": data.groups_full,
                    "target": target("groups", None, &[], format!("{root}/office/groups")),
                }),
            );
        }
    }
    if access.inbox
        && let Some(r) = data.reach.as_ref().filter(|r| !r.archived)
        && let Some(body) = r.body.as_deref()
    {
        o.insert(
            "lastNotice".into(),
            json!({
                "noticeId": r.notice_id, "quote": quote(body), "publishedAt": r.published_at.to_rfc3339(),
                "target": target("notice", Some(r.notice_id), &[], format!("{root}/inbox/notices/{}", r.notice_id)),
            }),
        );
    }
    if let Some(f) = fees {
        let base = format!("{root}/finance/tuition");
        o.insert(
            "fees".into(),
            json!({
                "outstanding": f.summary.outstanding, "overdue": f.summary.overdue, "collectedThisMonth": f.summary.collected_month,
                "overdueCharges": f.summary.overdue_charges, "overduePayers": f.summary.overdue_payers,
                "recentPayments": f.payments.recent.iter().map(|p| json!({
                    "payerId": p.payer_guardian_id, "payerName": p.payer, "kind": p.kind, "amount": p.amount, "receivedOn": p.received_on.to_string(),
                    "target": target("payer", Some(p.payer_guardian_id), &[], format!("{base}/payers/{}", p.payer_guardian_id)),
                })).collect::<Vec<_>>(),
                "todayByMethod": f.payments.today.iter().map(|(method, amount)| json!({ "method": method, "amount": amount })).collect::<Vec<_>>(),
                "recordTarget": may(actor, Action::RecordTuition).then(|| target("payers", None, &[], format!("{base}/payers"))),
                "target": target("tuition_follow_up", None, &[], base.clone()),
                "overdueTarget": target("tuition_follow_up", None, &[("status", "overdue".into())], format!("{base}?status=overdue")),
            }),
        );
    }
    out
}

async fn summary(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, providers: Option<Extension<AttentionProviders>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = req.actor.clone();
    if !matches!(actor.role, Role::Director | Role::Administrator | Role::FinanceOfficer) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let now = now_utc(&config);
    let today = school_today(&actor, now);
    let access = OfficeAccess::of(&actor);
    let data = if actor.role.is_office() {
        db::homes::office(&req, today, now).await.map_err(|e| auth.internal(e))?
    } else {
        OfficeHome::default()
    };
    // 006 US5: the fee figures for whoever may view tuition, as on the web home.
    let fees = if may(&actor, Action::ViewTuition) {
        Some(Fees {
            summary: reads::summary(&req.tx, actor.school.today).await.map_err(|e| auth.internal(e))?,
            payments: reads::home_payments(&req.tx, actor.school.today, crate::web::finance::follow_up::RECENT).await.map_err(|e| auth.internal(e))?,
        })
    } else {
        None
    };
    let tr = crate::page::translator_for_actor(&actor);
    let cards = providers.map(|Extension(p)| p).unwrap_or_default().collect(&req, tr).await.map_err(|e| auth.internal(e))?;
    let badge = if actor.role.is_office() {
        Some(db::notification_center::badge(&req).await.map_err(|e| auth.internal(e))?)
    } else {
        None
    };
    // 059 FR-010: its own field, because an installed app takes an unknown `info` line for a contract.
    let announced = if access.registers { db::pupil_absences::count(&req.tx, today).await.map_err(|e| auth.internal(e))? } else { 0 };
    let setup = crate::setup::of(&req, tr).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let mut summary = summary_json(&actor, &data, access, fees.as_ref(), today, now, &fmt, &cards);
    if let Some(badge) = badge {
        summary["notificationUnreadBadge"] = json!(badge);
    }
    if announced > 0 {
        let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
        let target = target("absent_today", None, &[("view", "announced".into())], format!("{root}/attendance/absent?view=announced"));
        summary["announcedAbsences"] = json!({ "count": announced, "target": target });
    }
    if let Some(setup) = setup {
        summary["setup"] = crate::setup::json(&setup);
    }
    Ok(reply(StatusCode::OK, &summary))
}

/// openapi `SearchResults`.
pub fn search_json(actor: &Actor, q: &str, groups: &[crate::search::Group]) -> Value {
    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let enc = crate::forms::url_encode(q);
    let groups: Vec<Value> = groups
        .iter()
        .map(|g| {
            let (item_screen, item_path, all_screen, all_path): (&str, &dyn Fn(Uuid) -> String, &str, String) = match g.kind {
                Kind::Students => ("student", &|id| format!("{root}/students/{id}"), "students", format!("{root}/students?q={enc}")),
                Kind::Guardians => ("guardian", &|id| format!("{root}/guardians/{id}"), "guardians", format!("{root}/guardians?q={enc}")),
                Kind::Staff(d) => (
                    "staff_member",
                    &|id| format!("{root}/office/staff/{id}"),
                    "staff_directory",
                    format!("{}?q={enc}", crate::web::office::staff::directory_path(actor, d)),
                ),
            };
            let items: Vec<Value> = g
                .hits
                .iter()
                .map(|h| {
                    let (kind, detail) = match &h.detail {
                        Detail::SchoolNumber(n) => ("school_number", Some(n.clone())),
                        Detail::Phone(n) => (if n.is_some() { "phone" } else { "none" }, n.clone()),
                        Detail::Title(Some(t), _) => ("title", Some(t.clone())),
                        Detail::Title(None, k) => ("staff_kind", Some(k.clone())),
                    };
                    json!({
                        "id": h.id, "nameAr": h.name_ar, "nameLatin": h.name_latin, "detailKind": kind, "detail": detail,
                        "target": target(item_screen, Some(h.id), &[], item_path(h.id)),
                    })
                })
                .collect();
            json!({
                "kind": g.kind.as_str(), "hasMore": g.has_more, "items": items,
                "allTarget": target(all_screen, None, &[("q", q.to_string())], all_path),
            })
        })
        .collect();
    json!({ "q": q, "minChars": crate::search::MIN_CHARS, "groups": groups })
}

async fn search(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<std::collections::HashMap<String, String>>) -> Result<Response, Problem> {
    let q: String = query.get("q").map(|s| s.trim().chars().take(80).collect()).unwrap_or_default();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let groups = crate::search::run(&req, &q).await.map_err(|e| auth.internal(e))?;
    let actor = req.actor.clone();
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &search_json(&actor, &q, &groups)))
}

/// `GET /spotlight` (044): the ranked rows of the field, for the apps and the director's MCP.
async fn spotlight(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Query(query): Query<std::collections::HashMap<String, String>>) -> Result<Response, Problem> {
    let params = crate::spotlight::Params { no_receipts: true, ..crate::spotlight::Params::read(&query) };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let hash = auth.token.hash();
    let now = now_utc(&config);
    let pending = crate::spotlight::run_roles(req, &hash, &params, now).await.map_err(|e| auth.internal(e))?;
    let answer = pending.finish(&mut conn, &hash, &params, now).await.map_err(|e| auth.internal(e))?;
    let answer = answer.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    Ok(reply(StatusCode::OK, &spotlight_json(&answer)))
}

fn spotlight_json(answer: &crate::spotlight::Answer) -> Value {
    let rows: Vec<Value> = answer
        .rows
        .iter()
        .map(|r| {
            json!({
                "id": r.id, "type": r.kind_of_row, "kind": r.record_kind, "title": r.title, "subtitle": r.subtitle,
                "icon": r.icon, "best": r.best, "record": r.record, "needs": r.needs, "task": r.task,
                "subject": r.subject, "membershipId": r.membership_id, "roleLabel": r.role_label,
                "target": r.target.as_ref().map(|t| {
                    let query: Vec<(&str, String)> = t.query.clone();
                    target(t.screen, t.id, &query, t.web_path.clone())
                }),
            })
        })
        .collect();
    let parts: Vec<Value> = answer
        .parts
        .iter()
        .map(|p| {
            json!({
                "kind": p.kind, "label": p.label, "problem": p.problem, "without": p.without,
                "choices": p.choices.iter().map(|c| json!({ "label": c.label, "q": c.q })).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "rows": rows, "total": answer.total, "minChars": crate::spotlight::MIN_CHARS, "suggestion": answer.suggestion,
        "parts": parts, "validUntil": answer.valid_until.map(|t| t.to_rfc3339()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::homes::office_view;
    use arabic::DigitSystem;
    use db::context::SchoolContext;
    use db::homes::{DaySession, GroupTile, RegisterRef, SessionRef};
    use db::inbox::NoticeReach;
    use db::staff::ContractEnd;
    use domain::Permission;
    use i18n::{Lang, Translator};

    fn school() -> SchoolContext {
        SchoolContext {
            slug: "x".into(),
            status: "active".into(),
            name_ar: "مدرسة".into(),
            name_latin: None,
            timezone: "Africa/Algiers".into(),
            today: NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            currency: "DZD".into(),
            currency_minor_units: 2,
            weekend_days: vec![5, 6],
            digit_system: "latn".into(),
            month_names: "maghreb".into(),
            calendar_display: "gregorian".into(),
            default_language: "ar".into(),
            enabled_languages: vec!["ar".into()],
            attendance_mode: "daily".into(),
            phone_region: "DZ".into(),
            palette_id: "sidr".into(),
            typeface: "readex_pro".into(),
            logo_object_key: None,
            contact_phone: None,
            contact_email: None,
            contact_address: None,
        }
    }

    fn actor(role: Role) -> Actor {
        Actor {
            session_id: Uuid::nil(),
            account_id: Uuid::nil(),
            membership_id: Uuid::nil(),
            person_id: Uuid::nil(),
            school_id: Uuid::nil(),
            role,
            permissions: Vec::<Permission>::new(),
            person_name_ar: None,
            person_name_latin: None,
            account_email: String::new(),
            preferred_language: None,
            appearance: "system".into(),
            form_of_address: None,
            school: school(),
            suggestion_box: false,
            group_chat: false,
            behaviour_unread: 0,
            paper_teachers: false,
            operator: None,
        }
    }

    fn busy() -> OfficeHome {
        OfficeHome {
            outstanding: 2,
            oldest_outstanding: Some(RegisterRef { session_id: Uuid::from_u128(7), group: "A1".into(), date: NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(), start: "09:00".into(), end: "10:00".into() }),
            applicants: 3,
            applicant_names: vec!["بلال".into()],
            applicants_unverified: 1,
            uncovered: 1,
            absent_to_contact: 4,
            first_uncovered: Some(SessionRef { group: "B2".into(), start: "14:00".into(), end: "15:00".into() }),
            reach: Some(NoticeReach { notice_id: Uuid::from_u128(9), published_at: Utc::now(), archived: false, body: Some("نص".into()), families: 10, opened: 4 }),
            contracts: vec![ContractEnd { staff_id: Uuid::nil(), name: "سمير".into(), kind: "regular".into(), ends_on: NaiveDate::from_ymd_opt(2027, 1, 5).unwrap() }],
            contracts_total: 1,
            upcoming: vec![DaySession { id: Uuid::from_u128(7), group_id: Uuid::nil(), cancelled: false, start: "16:00".into(), end: "17:00".into(), group: "C3".into(), room: None, teacher: None }],
            upcoming_total: 1,
            day: vec![],
            day_total: 0,
            groups: vec![GroupTile { id: Uuid::from_u128(5), label: "C3".into(), teacher: None, enrolled: 12, capacity: Some(12) }],
            groups_total: 1,
            ..OfficeHome::default()
        }
    }

    fn both(role: Role, home: &OfficeHome) -> (crate::homes::OfficeHomeView, Value) {
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        let a = actor(role);
        let access = OfficeAccess { registers: true, enrolment: true, cover: true, groups: true, staff: true, inbox: true, timetable: true };
        let fmt = SchoolFormat::new(&a.school, tr);
        let today = a.school.today;
        let now = today.and_hms_opt(9, 0, 0).unwrap().and_utc();
        let view = office_view(home, &Default::default(), access, "x", "/s/x/director", today, now, &fmt, tr);
        (view, summary_json(&a, home, access, None, today, now, &fmt, &[]))
    }

    fn ids(v: &Value, key: &str) -> Vec<String> {
        v.as_array().unwrap().iter().map(|d| d[key].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn the_summary_lists_the_web_decisions_in_the_web_order() {
        // FR-045, FR-052: one builder decides rows, order, the filled action and the calm state.
        for home in [busy(), OfficeHome::default(), OfficeHome { applicants: 1, ..OfficeHome::default() }, OfficeHome { absent_to_contact: 2, ..OfficeHome::default() }] {
            let (view, json) = both(Role::Director, &home);
            let web: Vec<_> = view.decisions.iter().map(|d| (d.id.to_string(), d.primary)).collect();
            let api: Vec<_> = json["decisions"]["items"].as_array().unwrap().iter().map(|d| (d["id"].as_str().unwrap().to_string(), d["primary"].as_bool().unwrap())).collect();
            // The pupils to contact are the web's row and a field of the summary (FR-021).
            assert_eq!(web.iter().filter(|(id, _)| id == "absent").count(), usize::from(json.get("absentToContact").is_some()));
            let web: Vec<_> = web.into_iter().filter(|(id, _)| id != "absent").collect();
            assert_eq!(web, api);
            assert_eq!(json["decisions"]["calm"].as_bool().unwrap(), !view.calm.is_empty());
            let web_info: Vec<_> = view.info.iter().map(|i| i.id.to_string()).collect();
            assert_eq!(web_info, ids(&json["info"], "id"));
        }
        let (_, json) = both(Role::Director, &busy());
        assert_eq!(ids(&json["decisions"]["items"], "id"), ["uncovered", "registers", "enrolment"]);
        assert_eq!(json["absentToContact"], 4);
        assert_eq!(json["decisions"]["items"][0]["primary"], true);
        assert_eq!(json["decisions"]["items"][1]["primary"], false);
        assert_eq!(json["decisions"]["items"][1]["remindSessionId"], json!(Uuid::from_u128(7)));
        assert_eq!(json["info"][0]["unread"], 6);
        assert_eq!(json["groups"]["tiles"][0]["full"], true);
        assert_eq!(json["quickActions"][1]["variant"], "primary");
    }

    #[test]
    fn a_finance_officer_gets_the_fee_block_and_nothing_else() {
        let a = actor(Role::FinanceOfficer);
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        let fmt = SchoolFormat::new(&a.school, tr);
        let today = a.school.today;
        let now = today.and_hms_opt(9, 0, 0).unwrap().and_utc();
        let fees = Fees {
            summary: reads::Summary { outstanding: 5, overdue: 3, overdue_charges: 2, overdue_payers: 1, collected_month: 9 },
            payments: reads::HomePayments { today: vec![("cash".into(), 700)], ..Default::default() },
        };
        let json = summary_json(&a, &OfficeHome::default(), OfficeAccess::default(), Some(&fees), today, now, &fmt, &[]);
        let keys: std::collections::BTreeSet<_> = json.as_object().unwrap().keys().map(String::as_str).collect();
        let expected = ["role", "date", "weekday", "now", "refreshSeconds", "quickActions", "attention", "fees"].into_iter().collect();
        assert_eq!(keys, expected, "no decision, info, attendance, timeline, group or notice key: {json}");
        assert_eq!(json["fees"]["overdueCharges"], 2);
        assert_eq!(json["fees"]["todayByMethod"], json!([{ "method": "cash", "amount": 700 }]));
        assert!(json["fees"]["recordTarget"].is_null(), "no payment to record without the grant");
        assert_eq!(json["quickActions"], json!([]));
        assert!(json["attention"].is_null());
    }

    /// 044 T016, FR-021: the stage 2 fixtures the clients test against have exactly the shape
    /// `spotlight_json` writes, and use only the screens and query keys of the contract.
    #[test]
    fn spotlight_fixtures_match_the_serialised_answer() {
        use crate::spotlight::{Answer, Choice, Part, Row, Target};
        use std::collections::BTreeSet;
        let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<BTreeSet<_>>();
        let answer = Answer {
            rows: vec![Row {
                id: "task:pay".into(),
                kind_of_row: "task",
                record_kind: Some("student"),
                title: "t".into(),
                subtitle: None,
                icon: "wallet",
                best: true,
                record: None,
                needs: None,
                task: Some("pay".into()),
                target: Some(Target { screen: "payment_new", id: Some(Uuid::nil()), query: vec![("amount", "5000".into())], web_path: "/s/x".into() }),
                tier: domain::spotlight::Tier::Exact,
                subject: None,
                membership_id: None,
                role_label: None,
                child: None,
            }],
            total: 1,
            suggestion: None,
            parts: vec![Part { kind: "amount", label: "5000".into(), problem: None, without: "q".into(), choices: vec![Choice { label: "l".into(), q: "q".into() }] }],
            valid_until: Some(Utc::now()),
        };
        let ours = spotlight_json(&answer);
        assert!(ours["validUntil"].as_str().is_some_and(|t| DateTime::parse_from_rfc3339(t).is_ok()), "{ours}");
        let (row, part) = (&ours["rows"][0], &ours["parts"][0]);
        let screens = [
            "register",
            "student_timetable",
            "session_change",
            "session_cancellation",
            "cover_options",
            "report_absence",
            "payment_new",
            "compose",
            "student_guardians",
            "payers",
            "new_lesson",
            "office_week",
        ];
        let query_keys = ["date", "student", "mark", "amount", "groups", "recipients", "staff", "staffName", "absence", "group", "teacher", "start", "once"];
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../specs/044-spotlight/contracts/fixtures");
        let index: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("index.json")).unwrap()).unwrap();
        let files = index.as_object().unwrap();
        assert!(files.len() >= 10, "{index}");
        let mut kinds = BTreeSet::new();
        for name in files.keys() {
            let fx: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(name)).unwrap()).unwrap();
            assert_eq!(keys(&fx), keys(&ours), "{name}");
            assert_eq!(fx["total"].as_u64(), Some(fx["rows"].as_array().unwrap().len() as u64), "{name}");
            for p in fx["parts"].as_array().unwrap() {
                assert_eq!(keys(p), keys(part), "{name}");
                assert!(["date", "time", "amount", "recipients"].contains(&p["kind"].as_str().unwrap()), "{name}");
                kinds.insert(p["kind"].as_str().unwrap().to_string());
                for c in p["choices"].as_array().unwrap() {
                    assert_eq!(keys(c), keys(&part["choices"][0]), "{name}");
                }
                // A part with a problem withholds the task rows (FR-009).
                if p["problem"].is_string() {
                    assert!(fx["rows"].as_array().unwrap().is_empty(), "{name}");
                }
            }
            for r in fx["rows"].as_array().unwrap() {
                assert_eq!(keys(r), keys(row), "{name}");
                let t = &r["target"];
                assert_eq!(keys(t), keys(&row["target"]), "{name}");
                assert!(screens.contains(&t["screen"].as_str().unwrap()), "{name}: {t}");
                assert!(t["query"].as_object().unwrap().keys().all(|k| query_keys.contains(&k.as_str())), "{name}: {t}");
            }
        }
        assert_eq!(kinds.len(), 3, "every part kind has a fixture");
    }
}
