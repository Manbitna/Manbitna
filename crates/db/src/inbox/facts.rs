//! Feature 050: what one claimed dispatch may say about its source. The claim has already checked
//! that the recipient may read the item; only names, titles and states are read here, never a body,
//! reason, note, mark or amount. A source with no query yet returns `None`, and the general line is sent.

use domain::message::{Facts, Kind, Person, Sender, Variant, first_name};
use tokio_postgres::Row;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;
use crate::context::Job;

/// The facts and the school settings that word their dates.
pub struct Found {
    pub kind: Kind,
    pub facts: Facts,
    pub month_names: String,
    pub calendar_display: String,
    pub timezone: String,
}

const HEAD: &str = "WITH d AS (
    SELECT d.school_id, d.intent_id, m.id AS membership_id, m.role::text AS role,
           s.month_names::text AS month_names, s.calendar_display::text AS calendar_display, s.timezone
    FROM inbox_dispatches d
    JOIN schools s ON s.id = d.school_id
    JOIN memberships m ON m.school_id = d.school_id AND m.id = $2
    WHERE d.school_id = app.current_school_id() AND d.id = $1
)";

/// A plain notice, its correction or its reminder (rows 3, 5, 25, 26, 37, 38). Child items,
/// attendance alerts and alerts naming an event are other rows.
const NOTICE: &str = "SELECT i.kind, i.reminder_id IS NOT NULL AS reminded, r.title,
    r.important AND r.request_acknowledgement AS essential,
    CASE WHEN n.attribution_kind = 'teacher' THEN n.attribution_label END AS teacher_name,
    p.form_of_address IS NOT DISTINCT FROM 'f' AS teacher_female,
    d.role, d.month_names, d.calendar_display, d.timezone
FROM d
JOIN inbox_alert_intents i ON i.school_id = d.school_id AND i.id = d.intent_id
JOIN inbox_notices n ON n.school_id = i.school_id AND n.id = i.notice_id
CROSS JOIN LATERAL (
    SELECT title, important, request_acknowledgement FROM inbox_notice_revisions r
    WHERE r.school_id = n.school_id AND r.notice_id = n.id ORDER BY r.sequence DESC LIMIT 1
) r
LEFT JOIN memberships a ON a.school_id = n.school_id AND a.id = n.author_id
LEFT JOIN persons p ON p.school_id = a.school_id AND p.id = a.person_id
WHERE i.feature_kind IS NULL AND i.event IS NULL AND i.kind <> 'attendance' AND n.attendance_event_id IS NULL
  AND NOT EXISTS (SELECT FROM inbox_child_items c WHERE c.school_id = n.school_id AND c.notice_id = n.id)";

/// Rows 16 to 18, 27 to 29, 35, 36 and 39. An intent may gather several sources; the last names it.
const FEATURE: &str = "SELECT i.feature_kind, i.event, d.role, d.month_names, d.calendar_display, d.timezone,
    t.title AS thread_title,
    t.id IS NOT NULL AND t.participant_person_id <> (SELECT person_id FROM memberships WHERE school_id = d.school_id AND id = d.membership_id)
        AND d.role IN ('director', 'administrator') AS office_side,
    (SELECT e.assignee_id FROM inbox_thread_events e WHERE e.school_id = d.school_id AND e.thread_id = t.id
        AND e.kind = 'assigned' ORDER BY e.sequence DESC LIMIT 1) AS assignee,
    d.membership_id,
    NOT EXISTS (SELECT FROM inbox_messages earlier WHERE earlier.school_id = d.school_id AND earlier.thread_id = t.id
        AND (earlier.sent_at, earlier.id) < (msg.sent_at, msg.id)) AS opens_thread,
    c.name AS conversation_name,
    c.kind AS conversation_kind,
    sg.title AS suggestion_title, sg.state AS suggestion_state,
    (SELECT count(*) FROM inbox_feature_sources f WHERE f.school_id = i.school_id AND f.intent_id = i.id) AS sources,
    a.role::text AS actor_role, coalesce(p.name_ar, p.name_latin) AS actor_name,
    p.form_of_address IS NOT DISTINCT FROM 'f' AS actor_female,
    coalesce(bcp.name_ar, bcp.name_latin) AS child_name, bst.sex = 'female' AS child_female
FROM d
JOIN inbox_alert_intents i ON i.school_id = d.school_id AND i.id = d.intent_id
CROSS JOIN LATERAL (
    SELECT f.source_id FROM inbox_feature_sources f
    WHERE f.school_id = i.school_id AND f.intent_id = i.id ORDER BY f.source_id DESC LIMIT 1
) f
LEFT JOIN inbox_messages msg ON i.feature_kind = 'message' AND msg.school_id = d.school_id AND msg.id = f.source_id
LEFT JOIN inbox_thread_events ev ON i.feature_kind = 'assignment' AND ev.school_id = d.school_id AND ev.id = f.source_id
LEFT JOIN inbox_threads t ON t.school_id = d.school_id AND t.id = coalesce(msg.thread_id, ev.thread_id)
LEFT JOIN inbox_child_items bci ON bci.school_id = t.school_id AND bci.notice_id = t.notice_id AND bci.item_type = 'behaviour_note'
LEFT JOIN students bst ON bst.school_id = bci.school_id AND bst.id = bci.student_id
LEFT JOIN persons bcp ON bcp.school_id = bst.school_id AND bcp.id = bst.person_id
LEFT JOIN conversation_posts post ON i.feature_kind = 'conversation' AND post.school_id = d.school_id AND post.id = f.source_id
LEFT JOIN conversations c ON c.school_id = post.school_id AND c.id = post.conversation_id
LEFT JOIN suggestions sg ON i.feature_kind LIKE 'suggestion%' AND sg.school_id = d.school_id AND sg.id = f.source_id
LEFT JOIN memberships a ON a.school_id = d.school_id AND a.id = coalesce(msg.actor_id, post.author_membership_id)
LEFT JOIN persons p ON p.school_id = a.school_id AND p.id = a.person_id";

/// The columns every other source returns: the line it is, and the facts that line names.
const COLUMNS: &str = "x.kind, x.variant, x.title, x.name, x.date, x.start, x.count,
    coalesce(cp.name_ar, cp.name_latin) AS child_name, st.sex = 'female' AS child_female,
    coalesce(tp.name_ar, tp.name_latin) AS teacher_name, tp.form_of_address IS NOT DISTINCT FROM 'f' AS teacher_female,
    d.month_names, d.calendar_display, d.timezone";

/// Turns `x` (kind, variant, student_id, teacher_person, title, name, date, start, count) into a row.
const PEOPLE: &str = "LEFT JOIN students st ON st.school_id = d.school_id AND st.id = x.student_id
LEFT JOIN persons cp ON cp.school_id = st.school_id AND cp.id = st.person_id
LEFT JOIN persons tp ON tp.school_id = d.school_id AND tp.id = x.teacher_person
WHERE x.kind IS NOT NULL";

/// Rows 1, 2, 4, 6 to 12, 14, 15, 19 to 22 and 30: notices that come from an event, not from a writer.
const EVENT: &str = "CROSS JOIN LATERAL (
    SELECT i.kind AS intent_kind, i.reminder_id, coalesce(i.event, item.event) AS event, n.id AS notice_id,
           n.attendance_event_id, item.student_id AS item_student, item.reply_to,
           -- 005 FR-034: a notice about two pupils of one reader names neither.
           (SELECT CASE WHEN count(DISTINCT p.student_id) = 1 THEN min(p.student_id::text)::uuid END
            FROM inbox_dispatches disp JOIN inbox_recipient_paths p
              ON p.school_id = disp.school_id AND p.recipient_id = disp.recipient_id
            WHERE disp.school_id = d.school_id AND disp.id = $1) AS path_student
    FROM inbox_alert_intents i
    JOIN inbox_notices n ON n.school_id = i.school_id AND n.id = i.notice_id
    LEFT JOIN inbox_child_items item ON item.school_id = n.school_id AND item.notice_id = n.id
    WHERE i.school_id = d.school_id AND i.id = d.intent_id AND i.feature_kind IS NULL
) src
LEFT JOIN attendance_outbox o ON o.school_id = d.school_id AND o.id = src.attendance_event_id
CROSS JOIN LATERAL (
    -- A presence request is its own notice.
    SELECT CASE WHEN src.event = 'urgent_request_cancelled' THEN 'urgent-cancelled'
                WHEN r.urgent THEN 'urgent-request' ELSE 'request' END AS kind,
           CASE WHEN src.event LIKE '%\\_reminded' THEN 'reminded' END AS variant,
           r.student_id, NULL::uuid AS teacher_person, NULL::text AS title, NULL::text AS name,
           CASE WHEN r.urgent THEN (r.sent_at AT TIME ZONE d.timezone)::date ELSE r.reply_by END AS date,
           CASE WHEN r.urgent THEN (r.sent_at AT TIME ZONE d.timezone)::time END AS start, NULL::bigint AS count
    FROM presence_requests r WHERE r.school_id = d.school_id AND r.id = src.notice_id
    UNION ALL
    SELECT 'note', CASE WHEN src.reminder_id IS NOT NULL THEN 'reminded' WHEN src.intent_kind = 'significant_correction' THEN 'corrected' END,
           src.item_student, m.person_id, NULL, NULL, NULL, NULL, NULL
    FROM memberships m WHERE m.school_id = d.school_id AND m.id = src.reply_to AND m.role = 'teacher'
      AND src.event = 'note_to_guardians'
    UNION ALL
    SELECT CASE WHEN src.event IN ('activity_invitation', 'activity_reminder') THEN 'invitation' ELSE 'activity-change' END,
           CASE src.event WHEN 'activity_reminder' THEN 'reminded' WHEN 'activity_changed' THEN 'changed'
                          WHEN 'activity_cancelled' THEN 'cancelled' END,
           s.student_id, NULL, NULL, a.name, a.day, a.starts, NULL
    FROM activity_students s JOIN activities a ON a.school_id = s.school_id AND a.id = s.activity_id
    WHERE s.school_id = d.school_id AND s.notice_id = src.notice_id
      AND (SELECT count(*) FROM activity_students o2 WHERE o2.school_id = s.school_id AND o2.notice_id = s.notice_id) = 1
    UNION ALL
    SELECT 'extra-family', CASE src.event WHEN 'extra_session_changed' THEN 'changed' WHEN 'extra_session_cancelled' THEN 'cancelled' END,
           src.path_student, NULL, NULL, NULL, s.session_date, s.start_time, NULL
    FROM extra_session_notices e JOIN sessions s ON s.school_id = e.school_id AND s.id = e.session_id
    WHERE e.school_id = d.school_id AND e.notice_id = src.notice_id
    UNION ALL
    SELECT 'session-family', c.kind, src.path_student, NULL, NULL, NULL, s.session_date, s.start_time, NULL
    FROM session_cancellation_notices e
    JOIN session_cancellations c ON c.school_id = e.school_id AND c.id = e.cancellation_id
    JOIN sessions s ON s.school_id = c.school_id AND s.id = c.session_id
    WHERE e.school_id = d.school_id AND e.notice_id = src.notice_id
    UNION ALL
    SELECT 'attendance', CASE WHEN m.effective_mark = 'absent' THEN 'absent' END,
           (o.payload->>'student_id')::uuid, NULL, NULL, NULL, NULL, NULL, NULL
    FROM student_attendance_effective m
    WHERE o.kind::text = 'attendance.visible' AND m.school_id = d.school_id AND m.mark_id = (o.payload->>'mark_id')::uuid
      AND m.effective_mark IN ('absent', 'late')
    UNION ALL
    SELECT 'arrival', NULL, (o.payload->>'student_id')::uuid, NULL, NULL, NULL, NULL,
           (o.created_at AT TIME ZONE d.timezone)::time, NULL
    WHERE o.kind::text = 'attendance.arrived'
    UNION ALL
    SELECT 'register', NULL, NULL, NULL, NULL, g.label, s.session_date, s.start_time, NULL
    FROM sessions s JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id
    WHERE o.kind::text = 'register.reminder' AND s.school_id = d.school_id AND s.id = (o.payload->>'session_id')::uuid
    UNION ALL
    SELECT 'cover', CASE WHEN c.kind <> 'assigned' THEN 'cancelled' WHEN c.supersedes_id IS NOT NULL THEN 'changed' END,
           NULL, NULL, NULL, g.label, s.session_date, s.start_time, NULL
    FROM cover_decisions c
    JOIN sessions s ON s.school_id = c.school_id AND s.id = c.session_id
    JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id
    WHERE o.kind::text = 'cover.decided' AND c.school_id = d.school_id AND c.id = (o.payload->>'decision_id')::uuid
    UNION ALL
    SELECT CASE WHEN o.kind::text = 'absence.reported' THEN 'absence-reported' ELSE 'absence' END,
           CASE WHEN o.kind::text = 'absence.withdrawn' THEN 'withdrawn' END,
           NULL, st.person_id, NULL, NULL, (a.starts_at AT TIME ZONE d.timezone)::date, NULL,
           CASE WHEN o.kind::text = 'absence.reported'
                THEN (SELECT count(*) FROM app.affected_sessions(a.id) s WHERE s.decision_id IS NULL) END
    FROM teacher_absences a JOIN staff st ON st.school_id = a.school_id AND st.id = a.staff_id
    WHERE o.kind::text LIKE 'absence.%' AND a.school_id = d.school_id AND a.id = (o.payload->>'absence_id')::uuid
) x";

/// Rows 10 and 13: an activity's supervisors and a pupil's progress.
const OTHER_FEATURE: &str = "CROSS JOIN LATERAL (
    SELECT i.feature_kind, i.event, f.source_id
    FROM inbox_alert_intents i
    CROSS JOIN LATERAL (SELECT f.source_id FROM inbox_feature_sources f
        WHERE f.school_id = i.school_id AND f.intent_id = i.id ORDER BY f.source_id DESC LIMIT 1) f
    WHERE i.school_id = d.school_id AND i.id = d.intent_id
) src
CROSS JOIN LATERAL (
    SELECT 'supervisor' AS kind, CASE src.event WHEN 'activity_changed' THEN 'changed' WHEN 'activity_cancelled' THEN 'cancelled' END AS variant,
           NULL::uuid AS student_id, NULL::uuid AS teacher_person, NULL::text AS title, a.name, a.day AS date,
           a.starts AS start, NULL::bigint AS count
    FROM activity_supervisors v JOIN activities a ON a.school_id = v.school_id AND a.id = v.activity_id
    WHERE src.feature_kind = 'activity' AND v.school_id = d.school_id AND v.id = src.source_id
    UNION ALL
    SELECT 'progress', NULL, disp.feature_pupil_id, NULL, NULL, NULL, NULL, NULL, NULL
    FROM inbox_dispatches disp
    WHERE src.feature_kind = 'progress' AND disp.school_id = d.school_id AND disp.id = $1
    UNION ALL
    SELECT 'activity-reply', NULL, NULL, NULL, NULL, a.name, NULL, NULL,
           (SELECT count(*) FROM inbox_feature_sources f2 WHERE f2.school_id = d.school_id AND f2.intent_id = d.intent_id)
    FROM activities a
    WHERE src.feature_kind = 'activity_reply' AND a.school_id = d.school_id AND a.id = src.source_id
    UNION ALL
    SELECT 'tuition-payment', NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL
    WHERE src.feature_kind = 'tuition_payment'
) x";

/// Rows 23, 24, 31 to 34: alerts to one staff member.
const STAFF: &str = "WITH d AS (
    SELECT a.school_id, a.event, a.target_id, a.actor_id, a.created_at, actor.role::text AS actor_role, actor.person_id AS actor_person,
           s.month_names::text AS month_names, s.calendar_display::text AS calendar_display, s.timezone
    FROM staff_alert_dispatches disp
    JOIN staff_alerts a ON a.school_id = disp.school_id AND a.id = disp.alert_id
    JOIN schools s ON s.id = a.school_id
    LEFT JOIN memberships actor ON actor.school_id = a.school_id AND actor.id = a.actor_id
    WHERE disp.school_id = app.current_school_id() AND disp.id = $1 AND a.membership_id = $2
)";

const STAFF_SOURCES: &str = "CROSS JOIN LATERAL (
    SELECT 'escalation' AS kind,
           CASE WHEN EXISTS (SELECT FROM presence_answers p WHERE p.school_id = r.school_id AND p.request_id = r.id AND p.kind = 'call_me')
                THEN 'call' END AS variant,
           r.student_id, NULL::uuid AS teacher_person, NULL::text AS title, NULL::text AS name, NULL::date AS date,
           NULL::time AS start, NULL::bigint AS count
    FROM presence_requests r WHERE d.event = 'urgent_request_escalated' AND r.school_id = d.school_id AND r.id = d.target_id
    UNION ALL
    SELECT 'presence-answered', NULL, r.student_id, NULL::uuid, NULL::text, NULL::text, NULL::date, NULL::time, NULL::bigint
    FROM presence_requests r WHERE d.event = 'presence_answered' AND r.school_id = d.school_id AND r.id = d.target_id
    UNION ALL
    SELECT CASE WHEN d.event = 'note_to_direction' THEN 'note-direction' ELSE 'note-reply' END,
           CASE WHEN d.event = 'note_to_direction' AND d.actor_role = 'guardian' THEN 'family'
                WHEN d.event = 'note_answered_to_author' AND d.actor_role IN ('director', 'administrator', 'support') THEN 'direction' END,
           app.behaviour_note_alert_pupil(d.target_id),
           CASE WHEN d.event = 'note_to_direction' AND d.actor_role = 'teacher' THEN d.actor_person END,
           NULL, NULL, NULL, NULL, NULL
    WHERE d.event IN ('note_to_direction', 'note_answered_to_author')
    UNION ALL
    SELECT CASE d.event WHEN 'extra_session_by_teacher' THEN 'extra-direction' WHEN 'extra_session_for_teacher' THEN 'extra-teacher'
                        WHEN 'session_cancelled_by_teacher' THEN 'teacher-cancel' ELSE 'office-session' END,
           CASE WHEN d.event = 'session_changed_by_office' THEN CASE WHEN s.status = 'cancelled' THEN 'cancelled'
                         -- 003 FR-025: a restoration writes its row in the alert's own transaction; anything else is a change.
                         WHEN EXISTS (SELECT FROM session_cancellations r WHERE r.school_id = s.school_id AND r.session_id = s.id
                                      AND r.kind = 'restored' AND r.created_at = d.created_at) THEN 'restored' ELSE 'changed' END
                WHEN d.event IN ('extra_session_by_teacher', 'extra_session_for_teacher') THEN
                    CASE WHEN s.status = 'cancelled' THEN 'cancelled'
                         WHEN EXISTS (SELECT FROM extra_session_events e WHERE e.school_id = s.school_id AND e.session_id = s.id
                                      AND e.kind = 'edited' AND e.at >= d.created_at - interval '1 second') THEN 'changed' END
           END,
           NULL, CASE WHEN d.event IN ('extra_session_by_teacher', 'session_cancelled_by_teacher') THEN d.actor_person END,
           NULL, g.label, s.session_date, s.start_time, NULL
    FROM sessions s JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id
    WHERE d.event IN ('extra_session_by_teacher', 'extra_session_for_teacher', 'session_cancelled_by_teacher', 'session_changed_by_office')
      AND s.school_id = d.school_id AND s.id = d.target_id
) x";

pub async fn for_staff_alert(job: &Job<'_>, dispatch: Uuid, membership: Uuid) -> Result<Option<Found>> {
    let sql = format!("{STAFF} SELECT {COLUMNS} FROM d {STAFF_SOURCES} {PEOPLE}");
    one(job, &sql, dispatch, membership).await
}

async fn one(job: &Job<'_>, sql: &str, dispatch: Uuid, membership: Uuid) -> Result<Option<Found>> {
    // `$2` is referenced by every head, so both parameters are always typed.
    let rows = job.tx.query_typed(sql, &[(&dispatch, Type::UUID), (&membership, Type::UUID)]).await?;
    Ok(rows.first().and_then(|row| {
        let (kind, facts) = event_facts(row)?;
        Some(Found {
            kind,
            facts,
            month_names: row.get("month_names"),
            calendar_display: row.get("calendar_display"),
            timezone: row.get("timezone"),
        })
    }))
}

fn event_facts(row: &Row) -> Option<(Kind, Facts)> {
    use Kind::*;
    let kind = match row.get::<_, &str>("kind") {
        "urgent-request" => UrgentRequest,
        "urgent-cancelled" => UrgentCancelled,
        "request" => Request,
        "note" => Note,
        "invitation" => Invitation,
        "activity-change" => ActivityChange,
        "extra-family" => ExtraFamily,
        "session-family" => SessionFamily,
        "attendance" => Attendance,
        "arrival" => Arrival,
        "register" => Register,
        "cover" => Cover,
        "absence" => Absence,
        "absence-reported" => AbsenceReported,
        "supervisor" => Supervisor,
        "progress" => Progress,
        "escalation" => Escalation,
        "note-direction" => NoteDirection,
        "note-reply" => NoteReply,
        "extra-direction" => ExtraDirection,
        "extra-teacher" => ExtraTeacher,
        "teacher-cancel" => TeacherCancel,
        "office-session" => OfficeSession,
        "presence-answered" => PresenceAnswered,
        "activity-reply" => ActivityReply,
        "tuition-payment" => TuitionPayment,
        _ => return None,
    };
    let variant = match row.get::<_, Option<&str>>("variant") {
        Some("reminded") => Variant::Reminded,
        Some("corrected") => Variant::Corrected,
        Some("changed") => Variant::Changed,
        Some("cancelled") => Variant::Cancelled,
        Some("restored") => Variant::Restored,
        Some("absent") => Variant::Absent,
        Some("withdrawn") => Variant::Withdrawn,
        Some("call") => Variant::Call,
        Some("family") => Variant::FamilyReply,
        Some("direction") => Variant::Direction,
        _ => Variant::Published,
    };
    let child = row.get::<_, Option<String>>("child_name").map(|full| Person {
        first: first_name(&full),
        full,
        female: row.get::<_, Option<bool>>("child_female").unwrap_or(false),
    });
    let facts = Facts {
        variant,
        child,
        teacher: teacher(row.get("teacher_name"), row.get("teacher_female")),
        title: row.get("title"),
        name: row.get("name"),
        date: row.get("date"),
        start: row.get("start"),
        count: row.get("count"),
        ..Facts::default()
    };
    Some((kind, facts))
}

pub async fn for_dispatch(job: &Job<'_>, dispatch: Uuid, membership: Uuid, feature: bool) -> Result<Option<Found>> {
    let source = if feature { OTHER_FEATURE } else { EVENT };
    let sql = format!("{HEAD} SELECT {COLUMNS} FROM d {source} {PEOPLE} AND $2::uuid IS NOT NULL");
    if let Some(found) = one(job, &sql, dispatch, membership).await? {
        return Ok(Some(found));
    }
    let sql = format!("{HEAD} {}", if feature { FEATURE } else { NOTICE });
    let rows = job.tx.query_typed(&sql, &[(&dispatch, Type::UUID), (&membership, Type::UUID)]).await?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let found = if feature { feature_facts(row) } else { Some(notice_facts(row)) };
    Ok(found.map(|(kind, facts)| Found {
        kind,
        facts,
        month_names: row.get("month_names"),
        calendar_display: row.get("calendar_display"),
        timezone: row.get("timezone"),
    }))
}

fn teacher(name: Option<String>, female: bool) -> Option<Person> {
    name.map(|full| Person { first: first_name(&full), full, female })
}

fn notice_facts(row: &Row) -> (Kind, Facts) {
    let staff = row.get::<_, &str>("role") != "guardian";
    let kind = match (staff, row.get::<_, bool>("essential")) {
        (false, true) => Kind::UrgentNotice,
        (false, false) => Kind::Notice,
        (true, true) => Kind::UrgentStaffNotice,
        (true, false) => Kind::StaffNotice,
    };
    // Staff rows have one line for the notice and its later versions.
    let variant = if staff {
        Variant::Published
    } else if row.get::<_, bool>("reminded") || row.get::<_, &str>("kind") == "reminder" {
        Variant::Reminded
    } else if row.get::<_, &str>("kind") == "significant_correction" {
        Variant::Corrected
    } else {
        Variant::Published
    };
    let teacher = teacher(row.get("teacher_name"), row.get("teacher_female"));
    let sender = teacher.is_none().then_some(Sender::Office);
    (kind, Facts { variant, teacher, sender, title: row.get("title"), ..Facts::default() })
}

fn feature_facts(row: &Row) -> Option<(Kind, Facts)> {
    let actor_role: Option<&str> = row.get("actor_role");
    let (teacher, sender) = match actor_role {
        Some("teacher") => (teacher(row.get("actor_name"), row.get("actor_female")), None),
        Some("guardian") => (None, Some(Sender::Guardian)),
        _ => (None, Some(Sender::Office)),
    };
    let base = Facts::default();
    Some(match row.get::<_, &str>("feature_kind") {
        // 054 FR-013: a direct message says only that there is a reply.
        "conversation" if row.get::<_, Option<&str>>("conversation_kind") == Some("direct") => {
            (Kind::ThreadReply, Facts { teacher, sender, ..base })
        }
        "conversation" => {
            let name: Option<String> = row.get("conversation_name");
            (Kind::Conversation, Facts { name: Some(name?), teacher, sender, ..base })
        }
        "message" | "assignment" if row.get::<_, Option<&str>>("event") == Some("author_answer_to_family") => {
            let child = row.get::<_, Option<String>>("child_name").map(|full| Person {
                first: first_name(&full),
                full,
                female: row.get::<_, Option<bool>>("child_female").unwrap_or(false),
            });
            (Kind::NoteAnswer, Facts { child, teacher, ..base })
        }
        "message" | "assignment" => {
            let title: Option<String> = row.get("thread_title");
            let office = row.get::<_, Option<bool>>("office_side").unwrap_or(false);
            let assignee: Option<Uuid> = row.get("assignee");
            let mine = assignee == Some(row.get("membership_id"));
            let assignment = row.get::<_, &str>("feature_kind") == "assignment";
            // The first message of an enquiry reaches the office as a new one, or as theirs to answer.
            if assignment || (office && row.get::<_, bool>("opens_thread")) {
                let variant = if assignment || mine { Variant::Assigned } else { Variant::Published };
                (Kind::Enquiry, Facts { variant, title, sender: Some(Sender::Guardian), ..base })
            } else {
                (Kind::ThreadReply, Facts { title, teacher, sender, ..base })
            }
        }
        "suggestion_decision" => {
            let variant = match row.get::<_, Option<&str>>("suggestion_state") {
                Some("adopted") => Variant::Adopted,
                Some("deferred") => Variant::Deferred,
                _ => return None,
            };
            (Kind::Decision, Facts { variant, title: row.get("suggestion_title"), ..base })
        }
        "suggestion_submission" => (Kind::NewSuggestion, Facts { count: Some(row.get("sources")), ..base }),
        _ => return None,
    })
}
