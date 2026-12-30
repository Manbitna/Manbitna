//! Reading notes: compose data, register counters, the feed and «ملاحظاتي», the student tab with
//! term counts, and the family's copy through its 005 item.

use chrono::{DateTime, NaiveDate, Utc};
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::{Kind, NOTE_ROW_COLUMNS, NOTE_ROWS, NoteRow, Pupil, Refusal, kind_of, may_write, note_row};
use crate::context::Request;

/// One pupil of the compose sheet: worded presets need the sex; the count is 005 FR-029's default
/// audience (every guardian with a current verified link), shown to the author (FR-011, FR-012).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposePupil {
    pub pupil: Pupil,
    pub guardian_recipients: i64,
}

/// The pupils the caller may write about, or `Forbidden` when any of them is out of reach.
pub async fn compose(req: &Request<'_>, students: &[Uuid]) -> Result<Vec<ComposePupil>, Refusal> {
    if !may_write(req, students).await? {
        return Err(Refusal::Forbidden);
    }
    let students = students.to_vec();
    let rows = req
        .tx
        .query_typed(
            "SELECT s.id, coalesce(p.name_ar, p.name_latin) AS name, s.sex::text AS sex,
                    (SELECT count(DISTINCT l.guardian_id) FROM guardian_links l
                      WHERE l.school_id = s.school_id AND l.student_id = s.id AND l.verified_at IS NOT NULL
                        AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on)) AS recipients
             FROM students s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id
             WHERE s.school_id = app.current_school_id() AND s.id = ANY ($1)
             ORDER BY array_position($1, s.id)",
            &[(&students, Type::UUID_ARRAY), (&req.actor.school.today, Type::DATE)],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| ComposePupil {
            pupil: Pupil { id: r.get("id"), name: r.get("name"), sex: r.get("sex") },
            guardian_recipients: r.get("recipients"),
        })
        .collect())
}

/// Notes per pupil written in this lesson that the caller can read (FR-002's row counter);
/// withdrawn notes do not count.
pub async fn lesson_counts(req: &Request<'_>, session: Uuid) -> Result<Vec<(Uuid, i64)>, Refusal> {
    let rows = req
        .tx
        .query_typed(
            "SELECT n.student_id, count(*) FROM behaviour_notes n
             WHERE n.school_id = app.current_school_id() AND n.session_ref = $1
               AND NOT EXISTS (SELECT FROM behaviour_note_events e WHERE e.school_id = n.school_id AND e.note_id = n.id
                               AND e.kind = 'withdrawn')
             GROUP BY n.student_id",
            &[(&session, Type::UUID)],
        )
        .await?;
    Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
}

/// Feed filters (FR-019) and «ملاحظاتي» (FR-024): the same query, narrowed by RLS.
#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub unread: bool,
    pub kind: Option<Kind>,
    /// Only notes with a follow-up date set.
    pub follow_up: bool,
    pub group: Option<Uuid>,
    pub author: Option<Uuid>,
    pub student: Option<Uuid>,
    /// Keyset cursor: the last row's `(sent_at, id)`.
    pub before: Option<(DateTime<Utc>, Uuid)>,
    /// Rows to read instead of a page (a printed list, 046).
    pub limit: Option<i64>,
}

pub const PAGE: i64 = 50;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub total: i64,
    pub unread: i64,
    pub incidents_open: i64,
    pub follow_ups_due: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Feed {
    pub rows: Vec<NoteRow>,
    pub summary: Summary,
    /// Present when another page exists.
    pub next: Option<(DateTime<Utc>, Uuid)>,
}

/// The feed for a director, the caller's own notes for a teacher (one query, 50 a page).
pub async fn list(req: &Request<'_>, filter: &Filter) -> Result<Feed, Refusal> {
    if !matches!(req.actor.role, domain::Role::Director | domain::Role::Teacher) {
        return Err(Refusal::Forbidden);
    }
    let page = filter.limit.unwrap_or(PAGE);
    let sql = format!(
        "WITH {NOTE_ROWS}, picked AS (
            SELECT {NOTE_ROW_COLUMNS} FROM note_rows
            WHERE ($2::text IS NULL OR kind = $2) AND (NOT $3 OR follow_up_on IS NOT NULL)
              AND ($4::uuid IS NULL OR group_id = $4) AND ($5::uuid IS NULL OR author_membership_id = $5)
              AND ($6::uuid IS NULL OR student_id = $6)
         ), shown AS (SELECT * FROM picked WHERE NOT $7 OR unread)
         SELECT *, (SELECT count(*) FROM picked) AS s_total, (SELECT count(*) FROM picked WHERE unread) AS s_unread,
                (SELECT count(*) FROM picked WHERE kind = 'incident' AND audience <> 'guardians' AND NOT direction_acknowledged
                   AND NOT withdrawn) AS s_incidents,
                (SELECT count(*) FROM picked WHERE follow_up_on <= $10 AND NOT withdrawn) AS s_due
         FROM shown
         WHERE $8::timestamptz IS NULL OR (sent_at, id) < ($8, $9)
         ORDER BY sent_at DESC, id DESC LIMIT {limit}",
        limit = page + 1
    );
    let kind = filter.kind.map(Kind::code);
    let (before_at, before_id) = filter.before.unzip();
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[
                (&req.actor.membership_id, Type::UUID),
                (&kind, Type::TEXT),
                (&filter.follow_up, Type::BOOL),
                (&filter.group, Type::UUID),
                (&filter.author, Type::UUID),
                (&filter.student, Type::UUID),
                (&filter.unread, Type::BOOL),
                (&before_at, Type::TIMESTAMPTZ),
                (&before_id, Type::UUID),
                (&req.actor.school.today, Type::DATE),
            ],
        )
        .await?;
    let mut feed = Feed::default();
    if let Some(r) = rows.first() {
        feed.summary = Summary {
            total: r.get("s_total"),
            unread: r.get("s_unread"),
            incidents_open: r.get("s_incidents"),
            follow_ups_due: r.get("s_due"),
        };
    }
    for r in rows.iter().take(page as usize) {
        feed.rows.push(note_row(r)?);
    }
    if rows.len() > page as usize {
        feed.next = feed.rows.last().map(|r| (r.sent_at, r.id));
    }
    Ok(feed)
}

/// A per-term count by latest kind, from the school's terms (FR-025). Withdrawn notes do not count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TermCount {
    pub term_id: Uuid,
    pub label: String,
    pub starts_on: NaiveDate,
    pub praise: i64,
    pub concern: i64,
    pub incident: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Timeline {
    pub rows: Vec<NoteRow>,
    /// The director's figures only (a teacher sees her own notes, FR-026).
    pub terms: Vec<TermCount>,
}

/// The student tab «السلوك» (FR-025, FR-026): every readable note about the pupil, newest first, and
/// for a director the term counts of the current year's terms.
pub async fn timeline(req: &Request<'_>, student: Uuid) -> Result<Timeline, Refusal> {
    let filter = Filter { student: Some(student), ..Filter::default() };
    let mut rows = Vec::new();
    let mut page = list(req, &filter).await?;
    loop {
        rows.append(&mut page.rows);
        let Some(next) = page.next else { break };
        // shortcut: pages of 50 until done; a pupil with hundreds of notes takes several queries.
        page = list(req, &Filter { before: Some(next), ..filter.clone() }).await?;
    }
    let mut terms = Vec::new();
    if req.actor.role == domain::Role::Director {
        let found = req
            .tx
            .query_typed(
                "SELECT t.id, t.label, t.starts_on,
                        count(*) FILTER (WHERE v.kind = 'praise') AS praise,
                        count(*) FILTER (WHERE v.kind = 'concern') AS concern,
                        count(*) FILTER (WHERE v.kind = 'incident') AS incident
                 FROM terms t
                 JOIN academic_years y ON y.school_id = t.school_id AND y.id = t.academic_year_id
                 LEFT JOIN behaviour_notes n ON n.school_id = t.school_id AND n.student_id = $1
                   AND (n.sent_at AT TIME ZONE $3)::date >= t.starts_on AND (n.sent_at AT TIME ZONE $3)::date < t.ends_on
                   AND NOT EXISTS (SELECT FROM behaviour_note_events e WHERE e.school_id = n.school_id AND e.note_id = n.id
                                   AND e.kind = 'withdrawn')
                 LEFT JOIN LATERAL (SELECT v.kind FROM behaviour_note_versions v WHERE v.school_id = n.school_id
                                    AND v.note_id = n.id ORDER BY v.version DESC LIMIT 1) v ON true
                 WHERE t.school_id = app.current_school_id()
                   AND y.id = (SELECT y2.id FROM academic_years y2 WHERE y2.school_id = t.school_id
                               AND y2.starts_on <= $2 ORDER BY y2.starts_on DESC LIMIT 1)
                 GROUP BY t.id, t.label, t.starts_on ORDER BY t.starts_on",
                &[(&student, Type::UUID), (&req.actor.school.today, Type::DATE), (&req.actor.school.timezone, Type::TEXT)],
            )
            .await?;
        terms = found
            .iter()
            .map(|r| TermCount {
                term_id: r.get("id"),
                label: r.get("label"),
                starts_on: r.get("starts_on"),
                praise: r.get("praise"),
                concern: r.get("concern"),
                incident: r.get("incident"),
            })
            .collect();
    }
    Ok(Timeline { rows, terms })
}

/// One version of the family's copy: kind and preset keys without «أخرى» (FR-011), text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FamilyVersion {
    pub version: i16,
    pub kind: Kind,
    pub motives: Vec<String>,
    pub body: Option<String>,
    pub at: DateTime<Utc>,
}

/// What a guardian reads (FR-016, FR-028, FR-029, FR-033): never `batch_id`, other pupils or
/// recipients.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FamilyNote {
    pub note_id: Uuid,
    pub student_id: Uuid,
    pub sex: String,
    pub author_name: String,
    /// `f` or `m` when set (worded «المعلّمة» / «المعلّم»).
    pub author_form: Option<String>,
    /// The role the author had when writing it (FR-046).
    pub author_role: String,
    pub sent_at: DateTime<Utc>,
    /// Oldest first; the last is current.
    pub versions: Vec<FamilyVersion>,
    pub withdrawn_reason: Option<String>,
    /// The role and the form of address of the person who withdrew it (FR-046).
    pub withdrawn_by: Option<(String, Option<String>)>,
    /// The director's signed word when the direction forwarded the note (FR-021).
    pub direction_word: Option<String>,
}

impl FamilyNote {
    pub fn current(&self) -> &FamilyVersion {
        self.versions.last().expect("a note has a first version")
    }

    pub fn corrected(&self) -> bool {
        self.versions.len() > 1
    }
}

/// The family's copy behind a 005 child-specific item (`notice` = the item's notice id), or `None`
/// when the caller is not a guardian recipient with a live link to the pupil, or the note was
/// withdrawn before the family opened it (`app.behaviour_note_for_item`).
pub async fn family_note(req: &Request<'_>, notice: Uuid) -> Result<Option<FamilyNote>, Refusal> {
    let rows = req
        .tx
        .query_typed("SELECT app.behaviour_note_for_item($1)", &[(&notice, Type::UUID)])
        .await?;
    let Some(value) = rows.first().and_then(|r| r.get::<_, Option<serde_json::Value>>(0)) else {
        return Ok(None);
    };
    parse_family(&value).map(Some)
}

/// The family's copies behind several of the guardian's items in one query (the child's page list,
/// FR-015); an item the caller may not read, or a note withdrawn before it was opened, is left out.
pub async fn family_notes(req: &Request<'_>, notices: &[Uuid]) -> Result<Vec<(Uuid, FamilyNote)>, Refusal> {
    let notices = notices.to_vec();
    let rows = req
        .tx
        .query_typed(
            "SELECT n, app.behaviour_note_for_item(n) FROM unnest($1::uuid[]) WITH ORDINALITY AS t(n, i) ORDER BY i",
            &[(&notices, Type::UUID_ARRAY)],
        )
        .await?;
    let mut out = Vec::new();
    for r in &rows {
        if let Some(value) = r.get::<_, Option<serde_json::Value>>(1) {
            out.push((r.get(0), parse_family(&value)?));
        }
    }
    Ok(out)
}

fn parse_family(value: &serde_json::Value) -> Result<FamilyNote, Refusal> {
    let bad = || Refusal::Db(crate::Error::Data("malformed behaviour family copy".into()));
    let text = |v: &serde_json::Value| v.as_str().map(str::to_owned);
    let time = |v: &serde_json::Value| v.as_str().and_then(|t| DateTime::parse_from_rfc3339(t).ok()).map(|t| t.with_timezone(&Utc));
    let mut versions = Vec::new();
    for v in value["versions"].as_array().ok_or_else(bad)? {
        versions.push(FamilyVersion {
            version: v["version"].as_i64().ok_or_else(bad)? as i16,
            kind: kind_of(v["kind"].as_str().ok_or_else(bad)?)?,
            motives: v["motives"].as_array().ok_or_else(bad)?.iter().filter_map(text).collect(),
            body: text(&v["body"]),
            at: time(&v["at"]).ok_or_else(bad)?,
        });
    }
    if versions.is_empty() {
        return Err(bad());
    }
    Ok(FamilyNote {
        note_id: text(&value["note_id"]).and_then(|v| v.parse().ok()).ok_or_else(bad)?,
        student_id: text(&value["student_id"]).and_then(|v| v.parse().ok()).ok_or_else(bad)?,
        sex: text(&value["sex"]).ok_or_else(bad)?,
        author_name: text(&value["author_name"]).unwrap_or_default(),
        author_form: text(&value["author_sex"]),
        author_role: text(&value["author_role"]).ok_or_else(bad)?,
        sent_at: time(&value["sent_at"]).ok_or_else(bad)?,
        versions,
        withdrawn_reason: value["withdrawn"].get("reason").and_then(text),
        withdrawn_by: value["withdrawn"].get("by_role").and_then(text).map(|role| (role, value["withdrawn"].get("by_sex").and_then(text))),
        direction_word: text(&value["direction_word"]),
    })
}

/// The notes that may make a «يحتاج انتباهك» card now (FR-044): incidents to the direction not yet
/// acknowledged, and follow-ups due, none withdrawn. Directors only (RLS gives others none).
pub async fn attention(req: &Request<'_>) -> Result<Vec<NoteRow>, Refusal> {
    if req.actor.role != domain::Role::Director {
        return Ok(Vec::new());
    }
    let sql = format!(
        "WITH {NOTE_ROWS} SELECT {NOTE_ROW_COLUMNS} FROM note_rows
         WHERE NOT withdrawn AND ((kind = 'incident' AND audience <> 'guardians' AND NOT direction_acknowledged)
                                  OR follow_up_on <= $2)
         ORDER BY sent_at DESC, id DESC LIMIT 100"
    );
    let rows = req
        .tx
        .query_typed(&sql, &[(&req.actor.membership_id, Type::UUID), (&req.actor.school.today, Type::DATE)])
        .await?;
    rows.iter().map(|r| note_row(r).map_err(Refusal::from)).collect()
}

/// The director's unread count (the navigation badge, FR-019) as a column of the context query in
/// `db::context::read_actor`: `app.behaviour_unread(b.membership_id)` runs LATERAL after `app.begin_request`, so it
/// costs no round trip; 0 for other roles.
pub(crate) const UNREAD_FACT: &str = "u AS behaviour_unread";
