//! The suggestion box of the demo school (feature 030): the teacher persona's ideas, one waiting, one
//! adopted and not yet opened, one deferred.

use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{ANCHOR, Ids, Rows, SCHOOL, ts};
use crate::Result;

pub struct Suggestion {
    pub id: Uuid,
    pub body: &'static str,
    /// 050 FR-019: optional.
    pub title: Option<&'static str>,
    /// Days before the anchor it was sent.
    pub sent: i64,
    pub state: &'static str,
    pub answer: Option<&'static str>,
    /// The author has opened the answer.
    pub seen: bool,
}

pub fn build(ids: &mut Ids) -> Vec<Suggestion> {
    [
        ("تخصيص رف في غرفة المعلمين لتبادل الوسائل التعليمية بين الأقسام.", 2, "received", None, true, Some("رف لتبادل الوسائل")),
        ("فتح المكتبة في استراحة الظهر يوما في الأسبوع.", 9, "adopted", Some("سنفتح المكتبة كل ثلاثاء بعد صلاة الظهر بدءا من الأسبوع المقبل. شكرا على الاقتراح."), false, Some("المكتبة في استراحة الظهر")),
        ("تخصيص قاعة هادئة لتصحيح الدفاتر بعد انتهاء الدروس.", 15, "deferred", Some("كل القاعات مشغولة حاليا. سنراجع توزيع القاعات مع بداية الفصل المقبل."), true, None),
    ]
    .into_iter()
    .map(|(body, sent, state, answer, seen, title)| Suggestion { id: ids.id(), body, title, sent, state, answer, seen })
    .collect()
}

/// Written as the owner, in the template's transaction.
pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    tx.execute("INSERT INTO public.suggestion_participation (school_id) VALUES ($1)", &[&SCHOOL]).await?;
    let Some(person) = r.teacher_persona.and_then(|staff| r.staff.iter().find(|s| s.id == staff)).map(|s| s.person) else {
        return Ok(());
    };
    for s in &r.suggestions {
        let sent = ts(ANCHOR - chrono::Duration::days(s.sent), "10:10:00");
        let answered = ts(ANCHOR - chrono::Duration::days(1), "15:00:00");
        let version: i32 = if s.answer.is_some() { 2 } else { 1 };
        let decided = s.answer.map(|_| version);
        let seen: i32 = if s.seen { version } else { 1 };
        let activity = if s.answer.is_some() { &answered } else { &sent };
        tx.execute(
            "INSERT INTO public.suggestions (id, school_id, author_person_id, author_role, body, sent_at, state, version, seen_version, decided_version, activity_at, title) \
             VALUES ($1, $2, $3, 'teacher', $4, $5::text::timestamptz, $6, $7, $8, $9, $10::text::timestamptz, $11)",
            &[&s.id, &SCHOOL, &person, &s.body, &sent, &s.state, &version, &seen, &decided, activity, &s.title],
        )
        .await?;
        if let Some(answer) = s.answer {
            tx.execute(
                "INSERT INTO public.suggestion_events (school_id, suggestion_id, version, state, explanation, actor_membership_id, at) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7::text::timestamptz)",
                &[&SCHOOL, &s.id, &version, &s.state, &answer, &r.director, &answered],
            )
            .await?;
        }
    }
    // A completed fictional window exercises cloning the feature references without sending on copy.
    if let Some(submission) = r.suggestions.first() {
        tx.execute(
            "WITH intent AS (
                 INSERT INTO inbox_alert_intents (id, school_id, revision, kind, complete, feature_kind, feature_ready_at)
                 VALUES (app.uuid_v7(), $1, 1, 'publication', true, 'suggestion_submission', $3::text::timestamptz)
                 RETURNING id
             )
             INSERT INTO inbox_feature_sources (school_id, intent_id, source_table, source_id)
             SELECT $1, id, 'suggestions', $2 FROM intent",
            &[&SCHOOL, &submission.id, &ts(ANCHOR - chrono::Duration::days(submission.sent), "10:15:00")],
        ).await?;
    }
    Ok(())
}
