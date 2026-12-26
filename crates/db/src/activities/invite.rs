//! Invitations, reminders and the family's side (047 US2). An invitation is one 005 child-specific
//! item per pupil (research R1), which `activity_students.notice_id` points at. Who may read one is
//! therefore 005's notice scope: a verified, current link to that pupil.

use domain::activities::ITEM_TYPE;
use domain::notifications::Event;

use super::*;
use domain::inbox::{ChildItem, Content, Flags, Selection};
use crate::inbox;

/// How many pupils a send or a reminder reached, and the alerts to announce after the commit.
#[derive(Clone, Debug, Default)]
pub struct Sent {
    pub count: i64,
    pub intents: Vec<Uuid>,
}

impl From<inbox::Refusal> for Refusal {
    fn from(e: inbox::Refusal) -> Self {
        match e {
            inbox::Refusal::Db(e) => Refusal::Db(e),
            inbox::Refusal::Forbidden => Refusal::Forbidden,
            _ => Refusal::Send,
        }
    }
}

pub(super) async fn published(req: &Request<'_>, id: Uuid) -> Outcome<Activity> {
    if locked(req, id).await? != State::Published {
        return Err(Refusal::Closed);
    }
    let found = get(req, id).await?;
    if found.day < req.actor.school.today {
        return Err(Refusal::Closed);
    }
    Ok(found)
}

/// The minors of the activity with a guardian to reach and no invitation yet.
pub(super) async fn uninvited(req: &Request<'_>, id: Uuid, day: NaiveDate) -> Outcome<Vec<Uuid>> {
    let rows = req
        .tx
        .query_typed(
            "SELECT s.student_id, st.date_of_birth FROM activity_students s \
               JOIN students st ON st.school_id = s.school_id AND st.id = s.student_id AND st.status = 'enrolled' \
              WHERE s.activity_id = $1 AND s.removed_at IS NULL AND s.notice_id IS NULL AND EXISTS ( \
                    SELECT FROM guardian_links l JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
                      JOIN persons p ON p.school_id = g.school_id AND p.id = g.person_id AND p.archived_at IS NULL \
                     WHERE l.school_id = s.school_id AND l.student_id = s.student_id AND l.verified_at IS NOT NULL \
                       AND daterange(l.starts_on, l.ends_on) @> $2)",
            &[(&id, Type::UUID), (&req.actor.school.today, Type::DATE)],
        )
        .await?;
    let mut ids = Vec::new();
    for row in &rows {
        if domain::students::age_on(row.try_get(1)?, day) < 18 {
            ids.push(row.try_get::<_, Uuid>(0)?);
        }
    }
    Ok(ids)
}

/// Sends an invitation for every minor of the activity who has a guardian to reach and none yet, so
/// a second call sends nothing (FR-008, FR-019). `body` is the item's text in the school language;
/// its first line is the title of the family's card. `key` is new for each call.
pub async fn invite(req: &Request<'_>, id: Uuid, body: &str, key: Uuid) -> Outcome<Sent> {
    direction(req)?;
    let activity = published(req, id).await?;
    let ids = uninvited(req, id, activity.day).await?;
    if ids.is_empty() {
        return Ok(Sent::default());
    }
    send(req, id, ids, Event::ActivityInvitation, body, key).await
}

/// One invitation item for each of these pupils, who must have none for the current round.
pub(super) async fn send(req: &Request<'_>, id: Uuid, ids: Vec<Uuid>, event: Event, body: &str, key: Uuid) -> Outcome<Sent> {
    let item = ChildItem {
        item_type: ITEM_TYPE.into(),
        urgent: false,
        event,
        attendance_guardians_only: false,
        teachers_may_send: false,
        reply_to: None,
    };
    let content = Content { title: None, body: body.into(), selection: Selection::Pupils { ids, item: Some(item) }, flags: Flags::default() };
    let draft = inbox::create_draft(req, key, &content).await?.id;
    let preview = inbox::preview(req, draft).await?;
    let publication = Uuid::from_u128(key.as_u128() ^ 1);
    // Every pupil chosen above has a guardian; `true` only covers a link ending in this very instant.
    let notice = inbox::publish_confirmed(req, draft, preview.draft_revision, &preview.audience_digest, publication, true).await?;
    let done = req
        .tx
        .query_typed(
            "UPDATE activity_students s SET notice_id = ci.notice_id FROM inbox_child_items ci \
              WHERE ci.school_id = s.school_id AND ci.draft_id = $2 AND ci.student_id = s.student_id AND s.activity_id = $1 \
             RETURNING s.student_id",
            &[(&id, Type::UUID), (&draft, Type::UUID)],
        )
        .await?;
    let count = done.len() as i64;
    record(req, id, "invited", actions::INVITED, json!({ "students": count })).await?;
    Ok(Sent { count, intents: inbox::dispatch::publication_intents(req, notice.id).await? })
}

/// Reminds the guardians of the unanswered pupils, or of one (FR-013), while they may still answer.
pub async fn remind(req: &Request<'_>, id: Uuid, student: Option<Uuid>) -> Outcome<Sent> {
    direction(req)?;
    let activity = published(req, id).await?;
    if !rules::guardian_can_answer(&activity.timing(), now(req).await?) {
        return Err(Refusal::Closed);
    }
    let rows = req
        .tx
        .query_typed(
            "SELECT s.notice_id FROM activity_students s JOIN activities a ON a.id = s.activity_id \
              WHERE s.activity_id = $1 AND s.removed_at IS NULL AND s.notice_id IS NOT NULL \
                AND ($2::uuid IS NULL OR s.student_id = $2) AND NOT EXISTS (SELECT FROM activity_answers x \
                    WHERE x.activity_id = s.activity_id AND x.student_id = s.student_id AND x.round = a.round)",
            &[(&id, Type::UUID), (&student, Type::UUID)],
        )
        .await?;
    let notices: Vec<Uuid> = rows.iter().map(|r| r.try_get(0)).collect::<std::result::Result<_, _>>()?;
    let intents = inbox::remind_items(req, &notices, Event::ActivityReminder).await?;
    let count = intents.len() as i64;
    if count > 0 {
        record(req, id, "reminded", actions::REMINDED, json!({ "students": count })).await?;
    }
    Ok(Sent { count, intents })
}

/// One pupil's invitation as their guardian sees it.
#[derive(Clone, Debug)]
pub struct Invitation {
    pub notice_id: Uuid,
    pub student_id: Uuid,
    pub activity_id: Uuid,
    pub name: String,
    pub place: String,
    pub day: NaiveDate,
    pub starts: NaiveTime,
    pub ends: NaiveTime,
    pub description: Option<String>,
    pub bring: Option<String>,
    pub consent_required: bool,
    pub reply_by: Option<NaiveDate>,
    pub state: State,
    pub cancel_reason: Option<String>,
    pub answer: Option<Answer>,
    pub note: Option<String>,
    pub answered_by: Option<String>,
    pub channel: Option<Channel>,
    pub answered_at: Option<DateTime<Utc>>,
    pub can_answer: bool,
}

/// The guardian's invitations, soonest first. `home` keeps those of today and later (FR-009, FR-031);
/// without it the past ones are listed too, as the child's page shows them.
pub async fn invitations(req: &Request<'_>, student: Option<Uuid>, home: bool) -> Outcome<Vec<Invitation>> {
    if req.actor.role != domain::Role::Guardian {
        return Err(Refusal::Forbidden);
    }
    let notices: Vec<Uuid> = inbox::child_items(req, student, home)
        .await?
        .into_iter()
        .filter(|i| i.item_type == ITEM_TYPE)
        .map(|i| i.notice_id)
        .collect();
    if notices.is_empty() {
        return Ok(Vec::new());
    }
    let now = now(req).await?;
    let rows = req
        .tx
        .query_typed(
            "SELECT s.notice_id, s.student_id, a.id, a.name, a.place, a.day, a.starts, a.ends, a.description, a.bring, \
                    a.consent_required, a.reply_by, a.state, l.answer, l.note, l.channel, l.at, \
                    coalesce(gp.name_ar, gp.name_latin), a.cancel_reason \
               FROM activity_students s JOIN activities a ON a.id = s.activity_id \
               LEFT JOIN LATERAL (SELECT x.answer, x.note, x.channel, x.at, x.guardian_id FROM activity_answers x \
                    WHERE x.activity_id = s.activity_id AND x.student_id = s.student_id AND x.round = a.round \
                    ORDER BY x.at DESC, x.id DESC LIMIT 1) l ON true \
               LEFT JOIN guardians gu ON gu.school_id = s.school_id AND gu.id = l.guardian_id \
               LEFT JOIN persons gp ON gp.school_id = gu.school_id AND gp.id = gu.person_id \
              WHERE s.notice_id = ANY($1) AND s.removed_at IS NULL AND a.state IN ('published', 'cancelled') \
              ORDER BY a.day, a.starts, a.id, s.student_id",
            &[(&notices, Type::UUID_ARRAY)],
        )
        .await?;
    let mut out = Vec::new();
    for r in &rows {
        let day: NaiveDate = r.try_get(5)?;
        if home && day < now.date() {
            continue;
        }
        let state = State::parse(r.try_get(12)?).unwrap_or(State::Discarded);
        let timing = Timing {
            state,
            day,
            starts: r.try_get(6)?,
            ends: r.try_get(7)?,
            consent_required: r.try_get(10)?,
            reply_by: r.try_get(11)?,
        };
        out.push(Invitation {
            notice_id: r.try_get(0)?,
            student_id: r.try_get(1)?,
            activity_id: r.try_get(2)?,
            name: r.try_get(3)?,
            place: r.try_get(4)?,
            day,
            starts: timing.starts,
            ends: timing.ends,
            description: r.try_get(8)?,
            bring: r.try_get(9)?,
            consent_required: timing.consent_required,
            reply_by: timing.reply_by,
            state,
            cancel_reason: r.try_get(18)?,
            answer: r.try_get::<_, Option<&str>>(13)?.and_then(Answer::parse),
            note: r.try_get(14)?,
            channel: r.try_get::<_, Option<&str>>(15)?.and_then(Channel::parse),
            answered_at: r.try_get(16)?,
            answered_by: r.try_get(17)?,
            can_answer: rules::guardian_can_answer(&timing, now),
        });
    }
    Ok(out)
}

/// A guardian's own answer (FR-010).
#[derive(Clone, Debug)]
pub struct FamilyAnswer {
    /// The caller's id: a repeated submit writes nothing.
    pub id: Uuid,
    pub answer: Answer,
    pub note: Option<String>,
    /// `App` or `Web`.
    pub channel: Channel,
}

pub async fn answer_as_guardian(req: &Request<'_>, activity: Uuid, student: Uuid, new: &FamilyAnswer) -> Outcome<()> {
    // The invitation is the right to answer: another family, a sibling or an ended link finds none.
    let found = invitations(req, Some(student), false).await?.into_iter().find(|i| i.activity_id == activity).ok_or(Refusal::NotFound)?;
    locked(req, activity).await?;
    let current = read(&req.tx, Some(activity)).await?.pop().ok_or(Refusal::NotFound)?;
    if !found.can_answer || !rules::guardian_can_answer(&current.timing(), now(req).await?) {
        return Err(Refusal::Closed);
    }
    let made = req
        .tx
        .query_typed(
            "INSERT INTO activity_answers (id, school_id, activity_id, student_id, round, answer, note, guardian_id, recorded_by, channel) \
             SELECT $1, a.school_id, a.id, $3, a.round, $4, $5, g.id, $6, $7 \
               FROM activities a JOIN guardians g ON g.school_id = a.school_id AND g.person_id = app.current_person_id() \
              WHERE a.id = $2 \
             ON CONFLICT (id) DO NOTHING RETURNING id",
            &[
                (&new.id, Type::UUID),
                (&activity, Type::UUID),
                (&student, Type::UUID),
                (&new.answer.as_str(), Type::TEXT),
                (&new.note, Type::TEXT),
                (&req.actor.membership_id, Type::UUID),
                (&new.channel.as_str(), Type::TEXT),
            ],
        )
        .await?;
    if !made.is_empty() {
        audit(&req.tx, req, req.request_id, &AuditEvent::new(actions::ANSWERED, ENTITY, activity)
            .change("student", Value::Null, json!(student))
            .change("answer", Value::Null, json!(new.answer.as_str())))
        .await?;
        // One entry per activity and per day, however many families answer.
        let day = chrono::Datelike::num_days_from_ce(&req.actor.school.today);
        super::tell_direction(req, activity, Uuid::from_u128(activity.as_u128().wrapping_add(day as u128))).await?;
    }
    Ok(())
}
