//! Reads of presence requests (data-model.md Projections). Rows carry codes, never translated words;
//! the app translates and drops the reason where a projection must not show it (FR-003, FR-039).

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use domain::presence::{AnswerKind, CollectorKind, Reason, SlotPolicy, State};
use serde_json::Value;
use tokio_postgres::Row;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::{Refusal, Result, handler};
use crate::context::Request;

#[derive(Clone, Debug)]
pub struct Slot {
    pub id: Uuid,
    pub starts_at: DateTime<Utc>,
    pub duration_min: i16,
}

#[derive(Clone, Debug)]
pub struct Handover {
    pub kind: CollectorKind,
    /// The guardian's name, or the name typed.
    pub collector: String,
    /// A relationship code for a guardian, the typed words otherwise.
    pub relationship: Option<String>,
    pub guardian_relationship_code: bool,
    pub recorded_by: String,
    pub at: DateTime<Utc>,
}

#[derive(Clone, Debug)]
pub struct RequestView {
    pub id: Uuid,
    pub student_id: Uuid,
    pub student_name: String,
    pub urgent: bool,
    pub reason: Option<Reason>,
    pub note: Option<String>,
    pub waiting_place: Option<String>,
    pub subject: Option<String>,
    pub message: Option<String>,
    pub slot_policy: Option<SlotPolicy>,
    pub reply_by: Option<NaiveDate>,
    pub group_id: Option<Uuid>,
    pub sent_by: String,
    pub sent_at: DateTime<Utc>,
    pub state: State,
    pub escalation_level: i16,
    pub slots: Vec<Slot>,
    pub handover: Option<Handover>,
    pub cancel_reason: Option<String>,
    /// A call about the request was logged (FR-027: stops escalation; FR-046: the card leaves).
    pub called: bool,
}

#[derive(Clone, Debug)]
pub struct AnswerRow {
    pub kind: AnswerKind,
    pub eta_min: Option<i16>,
    pub other_name: Option<String>,
    pub other_relationship: Option<String>,
    pub slot_id: Option<Uuid>,
    pub proposed_at: Option<DateTime<Utc>>,
    pub at: DateTime<Utc>,
}

/// One recipient guardian of a request.
#[derive(Clone, Debug)]
pub struct GuardianState {
    pub guardian_id: Uuid,
    pub person_id: Uuid,
    pub name: String,
    pub relationship: String,
    /// The guardian's grammatical form (`f`/`m`) for gendered words, if known.
    pub form: Option<String>,
    /// The link is still current (re-checked now).
    pub live: bool,
    pub app_active: bool,
    /// An alert about this request can reach the guardian: an active device, or email alerts (FR-065).
    pub reachable: bool,
    pub opened_at: Option<DateTime<Utc>>,
    pub answer: Option<AnswerRow>,
}

/// What a row needs first (FR-021), in sort order.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RowState {
    CallMe,
    /// No verified guardian received the request: nobody was told, and somebody must call (FR-065).
    NoGuardian,
    NotReached,
    NoAnswer,
    Coming,
    SomeoneElse,
    Answered,
    HandedOver,
    Cancelled,
    Closed,
}

impl RowState {
    pub fn json(self) -> &'static str {
        match self {
            Self::CallMe => "callMe",
            // Installed iPhone apps refuse an enum value they do not know (R18): `noGuardian` beside it tells them apart.
            Self::NoGuardian | Self::NotReached => "notReached",
            Self::NoAnswer => "noAnswer",
            Self::Coming => "coming",
            Self::SomeoneElse => "someoneElse",
            Self::Answered => "answered",
            Self::HandedOver => "handedOver",
            Self::Cancelled => "cancelled",
            Self::Closed => "closed",
        }
    }
}

impl GuardianState {
    pub fn row_state(&self, request: State) -> RowState {
        match (request, &self.answer) {
            (State::HandedOver, _) => RowState::HandedOver,
            (State::Cancelled, _) => RowState::Cancelled,
            (State::Closed, _) => RowState::Closed,
            (_, Some(a)) => match a.kind {
                AnswerKind::CallMe => RowState::CallMe,
                AnswerKind::Coming => RowState::Coming,
                AnswerKind::SomeoneElse => RowState::SomeoneElse,
                AnswerKind::Slot | AnswerKind::Propose => RowState::Answered,
            },
            (_, None) if !self.live || !self.reachable => RowState::NotReached,
            (_, None) => RowState::NoAnswer,
        }
    }
}

/// The pupil's state from its guardians: a call request first, then an answer that settles it, then
/// nobody reachable, else no answer.
pub fn pupil_state(state: State, guardians: &[GuardianState]) -> RowState {
    let states: Vec<RowState> = guardians.iter().map(|g| g.row_state(state)).collect();
    match state {
        State::HandedOver => return RowState::HandedOver,
        State::Cancelled => return RowState::Cancelled,
        State::Closed => return RowState::Closed,
        State::Open => {}
    }
    if guardians.is_empty() {
        return RowState::NoGuardian;
    }
    for wanted in [RowState::CallMe, RowState::Coming, RowState::SomeoneElse, RowState::Answered] {
        if states.contains(&wanted) {
            return wanted;
        }
    }
    if states.iter().all(|s| *s == RowState::NotReached) { RowState::NotReached } else { RowState::NoAnswer }
}

#[derive(Clone, Debug)]
pub struct HistoryRow {
    pub kind: String,
    pub at: DateTime<Utc>,
    pub actor: Option<String>,
    pub level: Option<i16>,
    pub data: Value,
    /// For `answered`: the answer and who gave it.
    pub answer: Option<(String, AnswerRow)>,
}

#[derive(Clone, Debug)]
pub struct CallRow {
    pub guardian: String,
    pub by: String,
    pub at: DateTime<Utc>,
    pub outcome: Option<String>,
}

#[derive(Clone, Debug)]
pub struct OfficeDetail {
    pub request: RequestView,
    pub guardians: Vec<GuardianState>,
    pub history: Vec<HistoryRow>,
    pub calls: Vec<CallRow>,
    pub escalated_to: Option<String>,
}

#[derive(Clone, Debug)]
pub struct GuardianDetail {
    pub request: RequestView,
    pub me: GuardianState,
    pub others: Vec<GuardianState>,
    pub school_phone: Option<String>,
}

// OFFSET 0 as in `guardians`.
const REQUEST: &str = "
    SELECT r.id, r.student_id, coalesce(sp.name_ar, sp.name_latin) AS student_name, r.urgent, r.reason, r.note,
           r.waiting_place, r.subject, r.message, r.slot_policy, r.reply_by, r.group_id,
           coalesce(bp.name_ar, bp.name_latin) AS sent_by, r.sent_at, r.state, r.escalation_level,
           h.collector_kind, coalesce(hgp.name_ar, hgp.name_latin, h.collector_name) AS collector,
           coalesce(hl.relationship::text, h.collector_relationship) AS collector_relationship,
           coalesce(hrp.name_ar, hrp.name_latin) AS recorded_by, h.recorded_at,
           (SELECT e.data ->> 'reason' FROM presence_request_events e WHERE e.school_id = r.school_id
              AND e.request_id = r.id AND e.kind = 'cancelled' LIMIT 1) AS cancel_reason,
           EXISTS (SELECT FROM family_contact_attempts f WHERE f.school_id = r.school_id
                     AND f.presence_request_id = r.id) AS called
    FROM presence_requests r
    CROSS JOIN LATERAL (SELECT x.* FROM students x WHERE x.school_id = r.school_id AND x.id = r.student_id OFFSET 0) s
    CROSS JOIN LATERAL (SELECT x.* FROM persons x WHERE x.school_id = r.school_id AND x.id = s.person_id OFFSET 0) sp
    CROSS JOIN LATERAL (SELECT x.* FROM memberships x WHERE x.school_id = r.school_id AND x.id = r.sent_by OFFSET 0) bm
    CROSS JOIN LATERAL (SELECT x.* FROM persons x WHERE x.school_id = r.school_id AND x.id = bm.person_id OFFSET 0) bp
    LEFT JOIN presence_handovers h ON h.school_id = r.school_id AND h.request_id = r.id
    LEFT JOIN guardians hg ON hg.school_id = h.school_id AND hg.id = h.guardian_id
    LEFT JOIN persons hgp ON hgp.school_id = hg.school_id AND hgp.id = hg.person_id
    LEFT JOIN LATERAL (SELECT l.relationship FROM guardian_links l WHERE l.school_id = h.school_id
                       AND l.guardian_id = h.guardian_id AND l.student_id = r.student_id
                       ORDER BY l.starts_on DESC LIMIT 1) hl ON true
    LEFT JOIN memberships hm ON hm.school_id = h.school_id AND hm.id = h.recorded_by
    LEFT JOIN persons hrp ON hrp.school_id = hm.school_id AND hrp.id = hm.person_id
    WHERE r.school_id = app.current_school_id()";

fn request_of(r: &Row, slots: Vec<Slot>) -> crate::Result<RequestView> {
    let code = |name: &str| -> crate::Result<String> { Ok(r.try_get(name)?) };
    let state = code("state")?;
    let handover = match r.try_get::<_, Option<String>>("collector_kind")? {
        Some(kind) => {
            let kind = CollectorKind::parse(&kind).ok_or_else(|| crate::Error::Data(kind.clone()))?;
            Some(Handover {
                kind,
                collector: r.try_get::<_, Option<String>>("collector")?.unwrap_or_default(),
                relationship: r.try_get("collector_relationship")?,
                guardian_relationship_code: kind == CollectorKind::Guardian,
                recorded_by: r.try_get::<_, Option<String>>("recorded_by")?.unwrap_or_default(),
                at: r.try_get("recorded_at")?,
            })
        }
        None => None,
    };
    Ok(RequestView {
        id: r.try_get("id")?,
        student_id: r.try_get("student_id")?,
        student_name: r.try_get::<_, Option<String>>("student_name")?.unwrap_or_default(),
        urgent: r.try_get("urgent")?,
        reason: r.try_get::<_, Option<String>>("reason")?.as_deref().and_then(Reason::parse),
        note: r.try_get("note")?,
        waiting_place: r.try_get("waiting_place")?,
        subject: r.try_get("subject")?,
        message: r.try_get("message")?,
        slot_policy: r.try_get::<_, Option<String>>("slot_policy")?.as_deref().and_then(SlotPolicy::parse),
        reply_by: r.try_get("reply_by")?,
        group_id: r.try_get("group_id")?,
        sent_by: r.try_get::<_, Option<String>>("sent_by")?.unwrap_or_default(),
        sent_at: r.try_get("sent_at")?,
        state: State::parse(&state).ok_or(crate::Error::Data(state))?,
        escalation_level: r.try_get("escalation_level")?,
        slots,
        handover,
        cancel_reason: r.try_get("cancel_reason")?,
        called: r.try_get("called")?,
    })
}

async fn request(req: &Request<'_>, id: Uuid) -> Result<Option<RequestView>> {
    let rows = req.tx.query_typed(&format!("{REQUEST} AND r.id = $1"), &[(&id, Type::UUID)]).await?;
    let Some(r) = rows.first() else { return Ok(None) };
    let slots = req
        .tx
        .query_typed(
            "SELECT id, starts_at, duration_min FROM presence_request_slots
             WHERE school_id = app.current_school_id() AND request_id = $1 ORDER BY starts_at, id",
            &[(&id, Type::UUID)],
        )
        .await?
        .iter()
        .map(|s| Slot { id: s.get(0), starts_at: s.get(1), duration_min: s.get(2) })
        .collect();
    Ok(Some(request_of(r, slots)?))
}

fn answer_of(r: &Row, prefix: &str) -> crate::Result<Option<AnswerRow>> {
    let kind: Option<String> = r.try_get(format!("{prefix}kind").as_str())?;
    let Some(kind) = kind.as_deref().and_then(AnswerKind::parse) else { return Ok(None) };
    Ok(Some(AnswerRow {
        kind,
        eta_min: r.try_get(format!("{prefix}eta_min").as_str())?,
        other_name: r.try_get(format!("{prefix}other_name").as_str())?,
        other_relationship: r.try_get(format!("{prefix}other_relationship").as_str())?,
        slot_id: r.try_get(format!("{prefix}slot_id").as_str())?,
        proposed_at: r.try_get(format!("{prefix}proposed_at").as_str())?,
        at: r.try_get(format!("{prefix}created_at").as_str())?,
    }))
}

/// The recipient guardians of each request in `ids`, with the current answer (latest row) of each.
// OFFSET 0 pins the join order: for a school too new for the planner's statistics it expects one row per table
// and pairs every guardian, link and recipient of the school (10 s in a busy demo database).
async fn guardians(req: &Request<'_>, ids: &[Uuid]) -> Result<Vec<(Uuid, GuardianState)>> {
    let rows = req
        .tx
        .query_typed(
            &format!("SELECT DISTINCT ON (rc.notice_id, l.guardian_id) rc.notice_id, l.guardian_id, g.person_id,
                    coalesce(gp.name_ar, gp.name_latin) AS name, l.relationship::text AS relationship,
                    gp.form_of_address AS form,
                    EXISTS (SELECT FROM inbox_live_paths lp WHERE lp.recipient_id = rc.id) AS live,
                    EXISTS (SELECT FROM memberships m JOIN inbox_devices d ON d.school_id = m.school_id AND d.membership_id = m.id
                              WHERE m.school_id = g.school_id AND m.person_id = g.person_id AND m.role = 'guardian'
                                AND m.status = 'active' AND d.revoked_at IS NULL AND d.expires_at > now()) AS app_active,
                    app.guardian_gets_email(g.person_id, (SELECT {category} FROM presence_requests r
                        WHERE r.school_id = rc.school_id AND r.id = rc.notice_id)) AS by_email,
                    (SELECT min(rr.recorded_at) FROM inbox_recipient_receipts rr WHERE rr.school_id = rc.school_id
                       AND rr.recipient_id = rc.id AND rr.event_kind = 'opened') AS opened_at,
                    a.kind AS a_kind, a.eta_min AS a_eta_min, a.other_name AS a_other_name,
                    a.other_relationship AS a_other_relationship, a.slot_id AS a_slot_id, a.proposed_at AS a_proposed_at,
                    a.created_at AS a_created_at
             FROM inbox_recipients rc
             CROSS JOIN LATERAL (SELECT x.* FROM inbox_recipient_paths x WHERE x.school_id = rc.school_id AND x.recipient_id = rc.id OFFSET 0) p
             CROSS JOIN LATERAL (SELECT x.* FROM guardian_links x WHERE x.school_id = rc.school_id AND x.id = p.guardian_link_id OFFSET 0) l
             CROSS JOIN LATERAL (SELECT x.* FROM guardians x WHERE x.school_id = rc.school_id AND x.id = l.guardian_id OFFSET 0) g
             CROSS JOIN LATERAL (SELECT x.* FROM persons x WHERE x.school_id = rc.school_id AND x.id = g.person_id OFFSET 0) gp
             LEFT JOIN LATERAL (SELECT * FROM presence_answers x WHERE x.school_id = rc.school_id
                                  AND x.request_id = rc.notice_id AND x.guardian_id = l.guardian_id
                                ORDER BY x.created_at DESC, x.id DESC LIMIT 1) a ON true
             WHERE rc.school_id = app.current_school_id() AND rc.notice_id = ANY ($1) AND rc.addressed_role = 'guardian'
             ORDER BY rc.notice_id, l.guardian_id, l.priority", category = super::ALERT_CATEGORY),
            &[(&ids, Type::UUID_ARRAY)],
        )
        .await?;
    let mut out = Vec::with_capacity(rows.len());
    for r in &rows {
        out.push((
            r.try_get(0).map_err(crate::Error::from)?,
            GuardianState {
                guardian_id: r.get(1),
                person_id: r.get(2),
                name: r.get::<_, Option<String>>("name").unwrap_or_default(),
                relationship: r.get("relationship"),
                form: r.get("form"),
                live: r.get("live"),
                app_active: r.get("app_active"),
                reachable: r.get::<_, bool>("app_active") || r.get::<_, bool>("by_email"),
                opened_at: r.get("opened_at"),
                answer: answer_of(r, "a_")?,
            },
        ));
    }
    Ok(out)
}

/// Office projection with history (FR-021, FR-032). Request handlers only.
pub async fn office_detail(req: &Request<'_>, id: Uuid) -> Result<OfficeDetail> {
    handler(req)?;
    let request = request(req, id).await?.ok_or(Refusal::Missing)?;
    let guardians = guardians(req, &[id]).await?.into_iter().map(|(_, g)| g).collect();
    let rows = req
        .tx
        .query_typed(
            "SELECT e.kind, e.at, coalesce(p.name_ar, p.name_latin) AS actor, e.level, e.data,
                    coalesce(tp.name_ar, tp.name_latin) AS target,
                    coalesce(agp.name_ar, agp.name_latin) AS answer_by,
                    a.kind AS a_kind, a.eta_min AS a_eta_min, a.other_name AS a_other_name,
                    a.other_relationship AS a_other_relationship, a.slot_id AS a_slot_id,
                    a.proposed_at AS a_proposed_at, a.created_at AS a_created_at
             FROM presence_request_events e
             LEFT JOIN memberships m ON m.school_id = e.school_id AND m.id = e.actor_id
             LEFT JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id
             LEFT JOIN memberships tm ON tm.school_id = e.school_id AND tm.id = (e.data ->> 'target')::uuid
             LEFT JOIN persons tp ON tp.school_id = tm.school_id AND tp.id = tm.person_id
             LEFT JOIN presence_answers a ON a.school_id = e.school_id AND a.id = (e.data ->> 'answer')::uuid
             LEFT JOIN guardians ag ON ag.school_id = a.school_id AND ag.id = a.guardian_id
             LEFT JOIN persons agp ON agp.school_id = ag.school_id AND agp.id = ag.person_id
             WHERE e.school_id = app.current_school_id() AND e.request_id = $1
             ORDER BY e.at, e.id",
            &[(&id, Type::UUID)],
        )
        .await?;
    let mut history = Vec::with_capacity(rows.len());
    let mut escalated_to = None;
    for r in &rows {
        let kind: String = r.get(0);
        let mut data: Value = r.get(4);
        if let Some(target) = r.get::<_, Option<String>>("target") {
            escalated_to = Some(target.clone());
            data["targetName"] = target.into();
        }
        let answer = answer_of(r, "a_")?.map(|a| (r.get::<_, Option<String>>("answer_by").unwrap_or_default(), a));
        history.push(HistoryRow { kind, at: r.get(1), actor: r.get(2), level: r.get(3), data, answer });
    }
    let calls = req
        .tx
        .query_typed(
            "SELECT coalesce(gp.name_ar, gp.name_latin), coalesce(sp.name_ar, sp.name_latin), f.started_at, f.outcome::text
             FROM family_contact_attempts f
             JOIN guardians g ON g.school_id = f.school_id AND g.id = f.guardian_id
             JOIN persons gp ON gp.school_id = g.school_id AND gp.id = g.person_id
             JOIN memberships m ON m.school_id = f.school_id AND m.id = f.started_by
             JOIN persons sp ON sp.school_id = m.school_id AND sp.id = m.person_id
             WHERE f.school_id = app.current_school_id() AND f.presence_request_id = $1
             ORDER BY f.started_at, f.id",
            &[(&id, Type::UUID)],
        )
        .await?
        .iter()
        .map(|r| CallRow {
            guardian: r.get::<_, Option<String>>(0).unwrap_or_default(),
            by: r.get::<_, Option<String>>(1).unwrap_or_default(),
            at: r.get(2),
            outcome: r.get(3),
        })
        .collect();
    Ok(OfficeDetail { request, guardians, history, calls, escalated_to })
}

/// Guardian projection (FR-016, FR-033): only a recipient guardian whose link to the pupil is current;
/// records the opening (005 FR-011). Everyone else gets `Missing`.
pub async fn guardian_detail(req: &Request<'_>, id: Uuid) -> Result<GuardianDetail> {
    if req.actor.role != domain::Role::Guardian {
        return Err(Refusal::Missing);
    }
    let mine = req
        .tx
        .query_typed(
            "SELECT p.recipient_id FROM inbox_live_paths p
             WHERE p.notice_id = $1 AND p.addressed_role = 'guardian' AND p.person_id = app.current_person_id()
               AND EXISTS (SELECT FROM presence_requests r WHERE r.school_id = p.school_id AND r.id = $1)
             LIMIT 1",
            &[(&id, Type::UUID)],
        )
        .await?;
    let recipient: Uuid = mine.first().ok_or(Refusal::Missing)?.get(0);
    req.tx
        .execute_typed(
            "INSERT INTO inbox_recipient_receipts (id, school_id, recipient_id, ack_epoch, event_kind, actor_id)
             VALUES (app.uuid_v7(), app.current_school_id(), $1, 1, 'opened', app.current_membership_id())
             ON CONFLICT DO NOTHING",
            &[(&recipient, Type::UUID)],
        )
        .await?;
    let request = request(req, id).await?.ok_or(Refusal::Missing)?;
    let mut all: Vec<GuardianState> = guardians(req, &[id]).await?.into_iter().map(|(_, g)| g).collect();
    let at = all.iter().position(|g| g.person_id == req.actor.person_id).ok_or(Refusal::Missing)?;
    let me = all.remove(at);
    // FR-016: co-guardians still linked; never a number.
    all.retain(|g| g.live);
    Ok(GuardianDetail {
        request,
        me,
        others: all,
        school_phone: req.actor.school.contact_phone.clone(),
    })
}

/// One request in a list (FR-021): the pupil's state from its guardians.
#[derive(Clone, Debug)]
pub struct Summary {
    pub request: RequestView,
    pub guardians: Vec<GuardianState>,
    pub state: RowState,
}

impl Summary {
    pub fn answered(&self) -> bool {
        self.guardians.iter().any(|g| g.answer.is_some()) || self.request.state == State::HandedOver
    }
    /// FR-046: escalated (or asked to be called) and no call logged yet.
    pub fn escalated(&self) -> bool {
        (self.request.escalation_level > 0 || self.state == RowState::CallMe) && !self.request.called
    }
}

async fn summaries(req: &Request<'_>, filter: &str, params: &[(&(dyn tokio_postgres::types::ToSql + Sync), Type)]) -> Result<Vec<Summary>> {
    let rows = req
        .tx
        .query_typed(&format!("{REQUEST} AND {filter} ORDER BY r.sent_at DESC, r.id LIMIT 200"), params)
        .await?;
    let mut requests = Vec::with_capacity(rows.len());
    for r in &rows {
        requests.push(request_of(r, Vec::new())?);
    }
    let ids: Vec<Uuid> = requests.iter().map(|r| r.id).collect();
    let mut by_request = guardians(req, &ids).await?;
    let mut out: Vec<Summary> = requests
        .into_iter()
        .map(|request| {
            let guardians: Vec<GuardianState> = by_request
                .iter()
                .filter(|(id, _)| *id == request.id)
                .map(|(_, g)| g.clone())
                .collect();
            let state = pupil_state(request.state, &guardians);
            Summary { request, guardians, state }
        })
        .collect();
    by_request.clear();
    out.sort_by(|a, b| a.state.cmp(&b.state).then(b.request.sent_at.cmp(&a.request.sent_at)));
    Ok(out)
}

/// Open or past requests, one row per pupil, sorted by what needs action (FR-021).
pub async fn list(req: &Request<'_>, open: bool) -> Result<Vec<Summary>> {
    handler(req)?;
    summaries(req, "(r.state = 'open') = $1", &[(&open, Type::BOOL)]).await
}

/// The pupil's requests for the office (banner on the pupil page, FR-022): open first.
pub async fn for_student(req: &Request<'_>, student: Uuid) -> Result<Vec<Summary>> {
    handler(req)?;
    summaries(req, "r.student_id = $1 AND r.state = 'open'", &[(&student, Type::UUID)]).await
}

#[derive(Clone, Debug)]
pub struct GroupView {
    pub id: Uuid,
    pub session_id: Uuid,
    pub group_label: String,
    pub session_date: NaiveDate,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub waiting_place: Option<String>,
    pub excluded: Value,
    pub rows: Vec<Summary>,
}

/// Group tracking (FR-021, FR-022).
pub async fn group(req: &Request<'_>, id: Uuid) -> Result<GroupView> {
    handler(req)?;
    let rows = req
        .tx
        .query_typed(
            "SELECT g.id, g.session_id, gr.label, s.session_date, s.start_time, s.end_time, g.waiting_place, g.excluded
             FROM presence_request_groups g
             JOIN sessions s ON s.school_id = g.school_id AND s.id = g.session_id
             JOIN groups gr ON gr.school_id = s.school_id AND gr.id = s.group_id
             WHERE g.school_id = app.current_school_id() AND g.id = $1",
            &[(&id, Type::UUID)],
        )
        .await?;
    let r = rows.first().ok_or(Refusal::Missing)?;
    let summaries = summaries(req, "r.group_id = $1", &[(&id, Type::UUID)]).await?;
    Ok(GroupView {
        id: r.get(0),
        session_id: r.get(1),
        group_label: r.get(2),
        session_date: r.get(3),
        start_time: r.get(4),
        end_time: r.get(5),
        waiting_place: r.get(6),
        excluded: r.get(7),
        rows: summaries,
    })
}

/// The groups of cancelled sessions on a day (the «حصص اليوم» row link, FR-022): session, group,
/// answered pupils and total. Empty for anyone but a request handler.
pub async fn groups_on(req: &Request<'_>, day: NaiveDate) -> Result<Vec<(Uuid, Uuid, i64, i64)>> {
    if super::handler(req).is_err() {
        return Ok(Vec::new());
    }
    let rows = req
        .tx
        .query_typed(
            "SELECT g.session_id, g.id,
                    count(*) FILTER (WHERE r.state = 'handed_over' OR EXISTS (SELECT FROM presence_answers a
                        WHERE a.school_id = r.school_id AND a.request_id = r.id)),
                    count(r.id)
             FROM presence_request_groups g
             JOIN sessions s ON s.school_id = g.school_id AND s.id = g.session_id AND s.session_date = $1
             JOIN presence_requests r ON r.school_id = g.school_id AND r.group_id = g.id AND r.state <> 'cancelled'
             WHERE g.school_id = app.current_school_id()
             GROUP BY g.session_id, g.id",
            &[(&day, Type::DATE)],
        )
        .await?;
    Ok(rows.iter().map(|r| (r.get(0), r.get(1), r.get(2), r.get(3))).collect())
}

/// Non-urgent open requests past their reply-by date with no answer (FR-046 follow-up card).
pub async fn follow_ups(req: &Request<'_>) -> Result<Vec<Summary>> {
    handler(req)?;
    summaries(
        req,
        "NOT r.urgent AND r.state = 'open' AND r.reply_by < (now() AT TIME ZONE (SELECT timezone FROM schools WHERE id = r.school_id))::date
         AND NOT EXISTS (SELECT FROM presence_answers a WHERE a.school_id = r.school_id AND a.request_id = r.id)
         AND $1::boolean",
        &[(&true, Type::BOOL)],
    )
    .await
}

/// The open urgent requests (Today strip, attention cards).
pub async fn open_urgent_list(req: &Request<'_>) -> Result<Vec<Summary>> {
    handler(req)?;
    summaries(req, "r.urgent AND r.state = 'open' AND $1::boolean", &[(&true, Type::BOOL)]).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(answer: Option<AnswerKind>, live: bool, app: bool) -> GuardianState {
        GuardianState {
            guardian_id: Uuid::nil(),
            person_id: Uuid::nil(),
            name: String::new(),
            relationship: "mother".into(),
            form: None,
            live,
            app_active: app,
            reachable: app,
            opened_at: None,
            answer: answer.map(|kind| AnswerRow {
                kind,
                eta_min: None,
                other_name: None,
                other_relationship: None,
                slot_id: None,
                proposed_at: None,
                at: Utc::now(),
            }),
        }
    }

    #[test]
    fn pupil_state_puts_what_needs_action_first() {
        assert_eq!(pupil_state(State::Open, &[g(None, true, true), g(Some(AnswerKind::CallMe), true, true)]), RowState::CallMe);
        assert_eq!(pupil_state(State::Open, &[g(None, true, true), g(Some(AnswerKind::Coming), true, true)]), RowState::Coming);
        assert_eq!(pupil_state(State::Open, &[g(None, true, false), g(None, false, true)]), RowState::NotReached);
        assert_eq!(pupil_state(State::Open, &[g(None, true, false), g(None, true, true)]), RowState::NoAnswer);
        assert_eq!(pupil_state(State::Open, &[]), RowState::NoGuardian);
        assert_eq!(pupil_state(State::HandedOver, &[g(None, true, true)]), RowState::HandedOver);
        assert_eq!(pupil_state(State::HandedOver, &[]), RowState::HandedOver);
        assert!(RowState::CallMe < RowState::NotReached && RowState::NoAnswer < RowState::Coming);
    }
}

/// The class of each group request of these ids: `(group request, class, label)` (046 filter).
pub async fn group_classes(req: &Request<'_>, ids: &[Uuid]) -> Result<Vec<(Uuid, Uuid, String)>> {
    handler(req)?;
    let rows = req
        .tx
        .query_typed(
            "SELECT g.id, gr.id, gr.label
             FROM presence_request_groups g
             JOIN sessions s ON s.school_id = g.school_id AND s.id = g.session_id
             JOIN groups gr ON gr.school_id = s.school_id AND gr.id = s.group_id
             WHERE g.school_id = app.current_school_id() AND g.id = ANY ($1)",
            &[(&ids, Type::UUID_ARRAY)],
        )
        .await?;
    Ok(rows.iter().map(|r| (r.get(0), r.get(1), r.get(2))).collect())
}
