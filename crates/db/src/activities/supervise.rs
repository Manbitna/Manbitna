//! Supervisors (047 US4): the direction asks, the person or the office replies, and a confirmed
//! supervisor reads the pupils until the day ends. The activity row is the grant: every read here
//! checks it again (FR-018). Alerts are 037 feature pushes, ids only.

use domain::notifications::Event;

use super::*;

/// One activity the current person supervises, or is asked to.
#[derive(Clone, Debug)]
pub struct Duty {
    pub supervisor_id: Uuid,
    pub activity_id: Uuid,
    pub name: String,
    pub place: String,
    pub day: NaiveDate,
    pub starts: NaiveTime,
    pub ends: NaiveTime,
    pub description: Option<String>,
    pub bring: Option<String>,
    pub state: State,
    pub cancel_reason: Option<String>,
    pub consent_required: bool,
    pub kind: SupervisorKind,
    /// The reply of the current round.
    pub accepted: Option<bool>,
    /// The activity is published and its day has not gone by.
    pub can_reply: bool,
    /// The pupil list is theirs to read now.
    pub reads: bool,
}

/// The current person's live rows that were asked or answered, soonest first, until the day ends. A
/// guardian sees the rows filed as guardian; every other role sees the teacher and staff ones.
pub async fn duties(req: &Request<'_>, activity: Option<Uuid>) -> Outcome<Vec<Duty>> {
    let guardian = req.actor.role == domain::Role::Guardian;
    if req.actor.role == domain::Role::Student {
        return Ok(Vec::new());
    }
    let today = req.actor.school.today;
    let rows = req
        .tx
        .query_typed(
            "SELECT v.id, a.id, a.name, a.place, a.day, a.starts, a.ends, a.description, a.bring, a.state, v.kind, r.accepted, a.consent_required, a.cancel_reason \
               FROM activity_supervisors v JOIN activities a ON a.id = v.activity_id \
               LEFT JOIN LATERAL (SELECT x.accepted FROM activity_supervisor_replies x \
                    WHERE x.supervisor_id = v.id AND x.round = a.round ORDER BY x.at DESC, x.id DESC LIMIT 1) r ON true \
              WHERE v.person_id = app.current_person_id() AND v.removed_at IS NULL AND (v.kind = 'guardian') = $1 \
                AND a.state IN ('published', 'cancelled') AND a.day >= $2 AND (v.asked_at IS NOT NULL OR r.accepted IS NOT NULL) \
                AND ($3::uuid IS NULL OR a.id = $3) \
              ORDER BY a.day, a.starts, a.id LIMIT 100",
            &[(&guardian, Type::BOOL), (&today, Type::DATE), (&activity, Type::UUID)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            let day: NaiveDate = r.try_get(4)?;
            let state = State::parse(r.try_get(9)?).unwrap_or(State::Discarded);
            let accepted: Option<bool> = r.try_get(11)?;
            Ok(Duty {
                supervisor_id: r.try_get(0)?,
                activity_id: r.try_get(1)?,
                name: r.try_get(2)?,
                place: r.try_get(3)?,
                day,
                starts: r.try_get(5)?,
                ends: r.try_get(6)?,
                description: r.try_get(7)?,
                bring: r.try_get(8)?,
                state,
                cancel_reason: r.try_get(13)?,
                consent_required: r.try_get(12)?,
                kind: SupervisorKind::parse(r.try_get(10)?).unwrap_or(SupervisorKind::Guardian),
                accepted,
                can_reply: state == State::Published && day >= today,
                reads: state == State::Published && rules::supervisor_reads(false, accepted == Some(true), day, today),
            })
        })
        .collect::<Result<_>>()
        .map_err(Refusal::Db)
}

/// The current person's part in one activity; nothing for anyone else, or once the day has gone by.
pub async fn duty(req: &Request<'_>, activity: Uuid) -> Outcome<Duty> {
    duties(req, Some(activity)).await?.pop().ok_or(Refusal::NotFound)
}

/// What a supervisor sees of a pupil: no number, no family, and a note only for staff (FR-014).
#[derive(Clone, Debug)]
pub struct SupervisedPupil {
    pub name: String,
    pub groups: String,
    pub answer: Option<Answer>,
    pub note: Option<String>,
}

pub async fn duty_pupils(req: &Request<'_>, duty: &Duty) -> Outcome<Vec<SupervisedPupil>> {
    // Read again rather than trust the caller's copy.
    let duty = duties(req, Some(duty.activity_id)).await?.pop().filter(|d| d.reads).ok_or(Refusal::NotFound)?;
    let notes = rules::reads_note(req.actor.role, Some(duty.kind), false);
    let rows = req
        .tx
        .query_typed(
            "SELECT coalesce(p.name_ar, p.name_latin), \
                    coalesce((SELECT string_agg(g.label, '، ' ORDER BY g.label) FROM group_enrolments e \
                              JOIN groups g ON g.school_id = e.school_id AND g.id = e.group_id \
                              WHERE e.student_id = st.id AND daterange(e.starts_on, e.ends_on) @> $2), ''), \
                    l.answer, CASE WHEN $3 THEN l.note END \
               FROM activity_students s JOIN activities a ON a.id = s.activity_id \
               JOIN students st ON st.school_id = s.school_id AND st.id = s.student_id AND st.status = 'enrolled' \
               JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
               LEFT JOIN LATERAL (SELECT x.answer, x.note FROM activity_answers x \
                    WHERE x.activity_id = s.activity_id AND x.student_id = s.student_id AND x.round = a.round \
                    ORDER BY x.at DESC, x.id DESC LIMIT 1) l ON true \
              WHERE s.activity_id = $1 AND s.removed_at IS NULL ORDER BY 1, st.id",
            &[(&duty.activity_id, Type::UUID), (&req.actor.school.today, Type::DATE), (&notes, Type::BOOL)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(SupervisedPupil {
                name: r.try_get(0)?,
                groups: r.try_get(1)?,
                answer: r.try_get::<_, Option<&str>>(2)?.and_then(Answer::parse),
                note: r.try_get(3)?,
            })
        })
        .collect::<Result<_>>()
        .map_err(Refusal::Db)
}

/// One reply in the current round. `id` is the caller's: a repeated submit writes nothing.
async fn replied(req: &Request<'_>, activity: Uuid, supervisor: Uuid, id: Uuid, accepted: bool) -> Outcome<()> {
    let made = req
        .tx
        .query_typed(
            "INSERT INTO activity_supervisor_replies (id, school_id, supervisor_id, round, accepted, recorded_by) \
             SELECT $1, a.school_id, $3, a.round, $4, $5 FROM activities a WHERE a.id = $2 \
             ON CONFLICT (id) DO NOTHING RETURNING id",
            &[
                (&id, Type::UUID),
                (&activity, Type::UUID),
                (&supervisor, Type::UUID),
                (&accepted, Type::BOOL),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    if !made.is_empty() {
        audit(&req.tx, req, req.request_id, &AuditEvent::new(actions::SUPERVISOR_REPLIED, ENTITY, activity)
            .change("supervisor", Value::Null, json!(supervisor))
            .change("accepted", Value::Null, json!(accepted)))
        .await?;
    }
    Ok(())
}

/// The supervisor's own reply (FR-017).
pub async fn reply(req: &Request<'_>, activity: Uuid, id: Uuid, accepted: bool) -> Outcome<()> {
    let found = duty(req, activity).await?;
    if locked(req, activity).await? != State::Published || !found.can_reply {
        return Err(Refusal::Closed);
    }
    replied(req, activity, found.supervisor_id, id, accepted).await?;
    Ok(super::tell_direction(req, activity, id).await?)
}

/// The direction's record of a reply given by phone or in person, or of one without an account.
pub async fn record_reply(req: &Request<'_>, activity: Uuid, supervisor: Uuid, id: Uuid, accepted: bool) -> Outcome<()> {
    direction(req)?;
    published(req, activity).await?;
    let rows = req
        .tx
        .query_typed(
            "SELECT 1 FROM activity_supervisors WHERE id = $2 AND activity_id = $1 AND removed_at IS NULL",
            &[(&activity, Type::UUID), (&supervisor, Type::UUID)],
        )
        .await?;
    if rows.is_empty() {
        return Err(Refusal::NotFound);
    }
    replied(req, activity, supervisor, id, accepted).await
}

/// Queues one 047 push for supervisor rows. The audience is read again at dispatch, so a removed
/// supervisor, a switched-off category and the sender get nothing.
pub(crate) async fn alert_supervisors(req: &Request<'_>, rows: &[Uuid], source: &str, event: Event) -> Result<Vec<Uuid>> {
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let intent = req
        .tx
        .query_typed(
            "WITH intent AS (
                 INSERT INTO inbox_alert_intents (id, school_id, revision, kind, feature_kind, feature_ready_at, event, category, actor_id)
                 VALUES (app.uuid_v7(), app.current_school_id(), 1, 'publication', 'activity', statement_timestamp(), $3, $4, $5)
                 RETURNING id
             ), sources AS (
                 INSERT INTO inbox_feature_sources (school_id, intent_id, source_table, source_id, source_version)
                 SELECT v.school_id, intent.id, $2, v.id, a.round FROM intent, activity_supervisors v
                   JOIN activities a ON a.id = v.activity_id WHERE v.id = ANY($1)
                 ON CONFLICT DO NOTHING
             ) SELECT id FROM intent",
            &[
                (&rows, Type::UUID_ARRAY),
                (&source, Type::TEXT),
                (&event.code(), Type::TEXT),
                (&event.category().code(), Type::TEXT),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    Ok(vec![intent[0].try_get(0)?])
}

/// Asks every supervisor not yet asked (FR-017), so a second call sends nothing. `count` is the rows
/// asked; one without an account gets no alert and the office records their reply.
pub async fn ask(req: &Request<'_>, id: Uuid) -> Outcome<Sent> {
    direction(req)?;
    published(req, id).await?;
    let rows = req
        .tx
        .query_typed(
            "UPDATE activity_supervisors SET asked_at = now() \
              WHERE activity_id = $1 AND removed_at IS NULL AND asked_at IS NULL RETURNING id",
            &[(&id, Type::UUID)],
        )
        .await?;
    let asked: Vec<Uuid> = rows.iter().map(|r| r.try_get(0)).collect::<std::result::Result<_, _>>()?;
    if asked.is_empty() {
        return Ok(Sent::default());
    }
    let intents = alert_supervisors(req, &asked, "activity_asked", Event::SupervisorRequested).await?;
    audit(&req.tx, req, req.request_id, &AuditEvent::new(actions::SUPERVISORS_ASKED, ENTITY, id)
        .change("supervisors", Value::Null, json!(asked.len())))
    .await?;
    Ok(Sent { count: asked.len() as i64, intents })
}
