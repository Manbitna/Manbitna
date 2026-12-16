//! The family side of the relationships (feature 002 T018; plan.md "002 provides"; research R6).
//!
//! [`Family`] implements the guardian and student methods of `domain::RelationshipProvider`, which
//! 001 declared and 003 and 004 extend with their own:
//!
//! | method | answer |
//! |---|---|
//! | `guardian_can_view_child` | the guardian's person has a link to the student current on the date |
//! | `guardian_can_see_charges` | such a link is the payer's **or** has `can_see_charges` |
//! | `guardian_receives_attendance` | such a link has `receives_attendance` |
//! | `student_owns_record` | the student's own person |
//! | `teacher_reaches_group`, `teacher_reaches_student` | feature 003's teaching-assignment reach, in `super::teacher` |
//!
//! The data queries [`guardian_children`], [`guardians_of`] and [`payers_of`] are not trait
//! methods: they belong to the db layer, and 003, 004, 005 and 006 call them through the re-export
//! `db::relationships::*`.
//!
//! "Current on D" is evaluated inside the reading SQL, with the school-local date `D` as a
//! parameter: `starts_on <= D AND (ends_on IS NULL OR D < ends_on)`. It is never decided in Rust
//! and never from the database clock. A shared surname, address or phone grants nothing: the only
//! relationship that counts is a row of `guardian_links`. Every query also names the caller's
//! school, on top of row-level security.
//!
//! The trait methods answer `false` when the database refuses: the caller is denied, never
//! admitted by an error.

use chrono::{DateTime, NaiveDate, Utc};
use domain::RelationshipProvider;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;
use crate::numbers::RevealedNumber;

/// The condition "this link is current on date `$n`", over the alias `l`.
macro_rules! current_on {
    ($n:literal) => {
        concat!(
            "l.starts_on <= ",
            $n,
            " AND (l.ends_on IS NULL OR ",
            $n,
            " < l.ends_on)"
        )
    };
}

/// The family relationships of the school of the open transaction.
pub struct Family<'a, C: GenericClient> {
    tx: &'a C,
}

impl<'a, C: GenericClient> Family<'a, C> {
    /// Reads inside `tx`, which must be the transaction of the request (its context decides the
    /// school).
    pub fn new(tx: &'a C) -> Self {
        Family { tx }
    }

    /// A link of the guardian's person to the student, current on `on`, with the extra condition
    /// (a fragment over the alias `l`, or empty).
    async fn linked(&self, person_id: Uuid, student_id: Uuid, on: NaiveDate, also: &str) -> bool {
        let sql = format!(
            "SELECT EXISTS (\
                SELECT FROM public.guardian_links l \
                  JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
                 WHERE l.school_id = (SELECT app.current_school_id()) \
                   AND g.person_id = $1 AND l.student_id = $2 AND {} {also})",
            current_on!("$3")
        );
        let rows = self
            .tx
            .query_typed(
                &sql,
                &[
                    (&person_id, Type::UUID),
                    (&student_id, Type::UUID),
                    (&on, Type::DATE),
                ],
            )
            .await;
        rows.ok()
            .and_then(|r| r.first().map(|row| row.get::<_, bool>(0)))
            .unwrap_or(false)
    }
}

impl<C: GenericClient> RelationshipProvider for Family<'_, C> {
    async fn guardian_can_view_child(
        &self,
        person_id: Uuid,
        student_id: Uuid,
        on: NaiveDate,
    ) -> bool {
        self.linked(person_id, student_id, on, "").await
    }

    async fn guardian_can_see_charges(
        &self,
        person_id: Uuid,
        student_id: Uuid,
        on: NaiveDate,
    ) -> bool {
        self.linked(
            person_id,
            student_id,
            on,
            "AND (l.is_payer OR l.can_see_charges)",
        )
        .await
    }

    async fn guardian_receives_attendance(
        &self,
        person_id: Uuid,
        student_id: Uuid,
        on: NaiveDate,
    ) -> bool {
        self.linked(person_id, student_id, on, "AND l.receives_attendance")
            .await
    }

    async fn student_owns_record(&self, person_id: Uuid, student_id: Uuid) -> bool {
        let rows = self
            .tx
            .query_typed(
                "SELECT EXISTS (SELECT FROM public.students s \
                  WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = $1 AND s.person_id = $2)",
                &[(&student_id, Type::UUID), (&person_id, Type::UUID)],
            )
            .await;
        rows.ok()
            .and_then(|r| r.first().map(|row| row.get::<_, bool>(0)))
            .unwrap_or(false)
    }

    async fn teacher_teaches_student(
        &self,
        person_id: Uuid,
        student_id: Uuid,
        on: NaiveDate,
    ) -> bool {
        super::teacher::reaches_student(self.tx, person_id, student_id, on).await
    }

    async fn teacher_teaches_group(&self, person_id: Uuid, group_id: Uuid, on: NaiveDate) -> bool {
        super::teacher::reaches_group(self.tx, person_id, group_id, on).await
    }

    // The teacher side (feature 003, `super::teacher`): assignment reach at the date asked, and (feature
    // 004, `super::cover`) the cover reach of a substitute: the covered session's roster for its date only.
    async fn teacher_reaches_group(&self, person_id: Uuid, group_id: Uuid, on: NaiveDate) -> bool {
        super::teacher::reaches_group(self.tx, person_id, group_id, on).await
            || super::cover::covers_group(self.tx, person_id, group_id, on).await
    }

    async fn teacher_reaches_student(
        &self,
        person_id: Uuid,
        student_id: Uuid,
        on: NaiveDate,
    ) -> bool {
        super::teacher::reaches_student(self.tx, person_id, student_id, on).await
            || super::cover::covers_student(self.tx, person_id, student_id, on).await
    }

    // Feature 004 (`super::cover`).
    async fn is_cover_coordinator(&self, membership_id: Uuid, on: NaiveDate) -> bool {
        super::cover::is_cover_coordinator(self.tx, membership_id, on).await
    }

    async fn can_write_register(
        &self,
        membership_id: Uuid,
        session_id: Uuid,
        _on: NaiveDate,
    ) -> bool {
        super::cover::register_access(self.tx, membership_id, session_id, None)
            .await
            .is_ok_and(|a| a.can_write())
    }

    async fn can_read_register(
        &self,
        membership_id: Uuid,
        session_id: Uuid,
        _on: NaiveDate,
    ) -> bool {
        super::cover::register_access(self.tx, membership_id, session_id, None)
            .await
            .is_ok_and(|a| a.can_read())
    }

    async fn can_convert_to_excused(
        &self,
        membership_id: Uuid,
        role: domain::Role,
        session_id: Uuid,
        on: NaiveDate,
    ) -> bool {
        if !super::cover::excuse_role_listed(self.tx, role.as_str()).await {
            return false;
        }
        // The setting lets an administrator convert; a teacher must also hold the register.
        role != domain::Role::Teacher
            || self.can_write_register(membership_id, session_id, on).await
    }
}

/// A child of a guardian, as the family app's chooser lists them (001 `ChildSummary`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedChild {
    pub student_id: Uuid,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    /// `applicant`, `enrolled`, `withdrawn` or `graduated`: a withdrawn child is shown as such.
    pub status: String,
    /// The child's sex: the words of a status and a relationship agree with it (FR-002).
    pub sex: domain::students::Sex,
    pub relationship: String,
    /// The current link's `is_payer`.
    pub is_payer: bool,
}

/// The students a guardian person is linked to on `on`, in the order of the link's start and the
/// child's name. Archived students are included: the guardian still reaches their history.
pub async fn guardian_children(
    tx: &impl GenericClient,
    person_id: Uuid,
    on: NaiveDate,
) -> Result<Vec<LinkedChild>> {
    let sql = format!(
        "SELECT s.id, p.name_ar, p.name_latin, s.status::text, l.relationship::text, l.is_payer, s.sex::text \
           FROM public.guardian_links l \
           JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
           JOIN public.students s ON s.school_id = l.school_id AND s.id = l.student_id \
           JOIN public.persons p ON p.school_id = s.school_id AND p.id = s.person_id \
          WHERE l.school_id = (SELECT app.current_school_id()) AND g.person_id = $1 AND {} \
          ORDER BY l.starts_on, p.name_search, s.id",
        current_on!("$2")
    );
    let rows = tx
        .query_typed(&sql, &[(&person_id, Type::UUID), (&on, Type::DATE)])
        .await?;
    rows.iter()
        .map(|r| {
            Ok(LinkedChild {
                student_id: r.try_get(0)?,
                name_ar: r.try_get(1)?,
                name_latin: r.try_get(2)?,
                status: r.try_get(3)?,
                relationship: r.try_get(4)?,
                is_payer: r.try_get(5)?,
                sex: {
                    let text: String = r.try_get(6)?;
                    domain::students::Sex::parse(&text)
                        .ok_or_else(|| crate::Error::Data(format!("unknown sex `{text}`")))?
                },
            })
        })
        .collect()
}

/// What the caller may know about how to reach a guardian. Present only for a caller who holds an
/// active `contact_visibility` grant (absent, never masked, without it; research R6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardianContact {
    /// The number current on the date, if the guardian has one.
    pub number: Option<RevealedNumber>,
    pub email: Option<String>,
    pub language: String,
}

/// One current link of a student with its guardian, in priority order (`GuardianLinkView`).
///
/// Everything but `contact` is the office's view; the caller narrows it for its role with
/// `domain::policy` (a teacher sees name, relationship and priority only; a finance officer sees
/// payers and `is_payer` and `can_see_charges` only).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardianLinkView {
    pub link_id: Uuid,
    pub guardian_id: Uuid,
    pub person_id: Uuid,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub relationship: String,
    pub priority: i16,
    pub receives_attendance: bool,
    pub can_see_charges: bool,
    pub is_payer: bool,
    pub starts_on: NaiveDate,
    /// The desk check of the relationship and payer role (data-model.md Guardian link): when, which
    /// kind of document and who. Office data, like the flags.
    pub link_verification: Option<DeskStamp>,
    /// The desk check of the guardian's own identity (data-model.md Guardian).
    pub identity_verification: Option<DeskStamp>,
    pub contact: Option<GuardianContact>,
}

/// A desk verification: when, the kind of document seen (never its number) and who checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeskStamp {
    pub verified_at: DateTime<Utc>,
    /// `id_card` or `family_booklet`.
    pub document: String,
    pub verified_by_name_ar: Option<String>,
    pub verified_by_name_latin: Option<String>,
}

/// The guardians linked to a student on `on`, in priority order (ties by link start, then id).
///
/// The contact comes from `app.reveal_contact_number` and the grant held by the request context,
/// so it is absent for a caller without `contact_visibility` whatever the caller passes. Whether
/// the caller may see this student at all (a teacher's reach) is for the calling code: this reads
/// by student id.
pub async fn guardians_of(
    tx: &impl GenericClient,
    student_id: Uuid,
    on: NaiveDate,
) -> Result<Vec<GuardianLinkView>> {
    let sql = format!(
        "SELECT l.id, g.id, g.person_id, p.name_ar, p.name_latin, l.relationship::text, l.priority, \
                l.receives_attendance, l.can_see_charges, l.is_payer, l.starts_on, \
                c.may_contact, p.email::text, g.contact_language::text, \
                n.contact_number_id, n.number_e164, n.verified_at, \
                l.verified_at, l.verification_document::text, lv.name_ar, lv.name_latin, \
                g.identity_verified_at, g.identity_verification_document::text, gv.name_ar, gv.name_latin \
           FROM public.guardian_links l \
           JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
           JOIN public.persons p ON p.school_id = g.school_id AND p.id = g.person_id \
          CROSS JOIN LATERAL (SELECT \
                (SELECT app.current_actor_kind()) = 'user' \
                AND (SELECT app.current_actor_role()) NOT IN ('student', 'guardian') \
                AND 'contact_visibility' = ANY (coalesce((SELECT app.current_permissions()), ARRAY[]::text[])) \
                AS may_contact) c \
           LEFT JOIN LATERAL app.reveal_contact_number(g.person_id, $2) n ON true \
           LEFT JOIN LATERAL (SELECT vp.name_ar, vp.name_latin FROM public.memberships vm \
                                JOIN public.persons vp ON vp.school_id = vm.school_id AND vp.id = vm.person_id \
                               WHERE vm.school_id = l.school_id AND vm.id = l.verified_by) lv ON true \
           LEFT JOIN LATERAL (SELECT vp.name_ar, vp.name_latin FROM public.memberships vm \
                                JOIN public.persons vp ON vp.school_id = vm.school_id AND vp.id = vm.person_id \
                               WHERE vm.school_id = g.school_id AND vm.id = g.identity_verified_by) gv ON true \
          WHERE l.school_id = (SELECT app.current_school_id()) AND l.student_id = $1 AND {} \
          ORDER BY l.priority, l.starts_on, l.id",
        current_on!("$2")
    );
    let rows = tx
        .query_typed(&sql, &[(&student_id, Type::UUID), (&on, Type::DATE)])
        .await?;
    rows.iter()
        .map(|r| {
            let may_contact: Option<bool> = r.try_get(11)?;
            let contact = if may_contact == Some(true) {
                let number_id: Option<Uuid> = r.try_get(14)?;
                let number = match number_id {
                    Some(contact_number_id) => Some(RevealedNumber {
                        contact_number_id,
                        number_e164: r.try_get(15)?,
                        verified_at: r.try_get(16)?,
                    }),
                    None => None,
                };
                Some(GuardianContact {
                    number,
                    email: r.try_get(12)?,
                    language: r.try_get(13)?,
                })
            } else {
                None
            };
            Ok(GuardianLinkView {
                link_id: r.try_get(0)?,
                guardian_id: r.try_get(1)?,
                person_id: r.try_get(2)?,
                name_ar: r.try_get(3)?,
                name_latin: r.try_get(4)?,
                relationship: r.try_get(5)?,
                priority: r.try_get(6)?,
                receives_attendance: r.try_get(7)?,
                can_see_charges: r.try_get(8)?,
                is_payer: r.try_get(9)?,
                starts_on: r.try_get(10)?,
                link_verification: desk_stamp(
                    r.try_get(17)?,
                    r.try_get(18)?,
                    r.try_get(19)?,
                    r.try_get(20)?,
                ),
                identity_verification: desk_stamp(
                    r.try_get(21)?,
                    r.try_get(22)?,
                    r.try_get(23)?,
                    r.try_get(24)?,
                ),
                contact,
            })
        })
        .collect()
}

fn desk_stamp(
    at: Option<DateTime<Utc>>,
    document: Option<String>,
    name_ar: Option<String>,
    name_latin: Option<String>,
) -> Option<DeskStamp> {
    Some(DeskStamp {
        verified_at: at?,
        document: document?,
        verified_by_name_ar: name_ar,
        verified_by_name_latin: name_latin,
    })
}

/// The persons accountable for a student's charges on `on`: the guardians whose current link has
/// `is_payer`, in priority order. 006 derives the payer of a charge with this, at the charge date.
pub async fn payers_of(
    tx: &impl GenericClient,
    student_id: Uuid,
    on: NaiveDate,
) -> Result<Vec<Uuid>> {
    let sql = format!(
        "SELECT g.person_id \
           FROM public.guardian_links l \
           JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
          WHERE l.school_id = (SELECT app.current_school_id()) AND l.student_id = $1 AND l.is_payer AND {} \
          ORDER BY l.priority, l.starts_on, l.id",
        current_on!("$2")
    );
    let rows = tx
        .query_typed(&sql, &[(&student_id, Type::UUID), (&on, Type::DATE)])
        .await?;
    let mut people: Vec<Uuid> = Vec::with_capacity(rows.len());
    for row in &rows {
        let person: Uuid = row.try_get(0)?;
        if !people.contains(&person) {
            people.push(person);
        }
    }
    Ok(people)
}

/// A change already scheduled for a current link (`ScheduledChange`): the next period, as what
/// differs from the current one, or the end of the link. Office data, like the flags.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduledLinkChange {
    pub guardian_id: Uuid,
    pub student_id: Uuid,
    /// The first day the next period applies, or the first day the link no longer applies.
    pub effective_on: NaiveDate,
    /// The scheduled change is an end.
    pub ends: bool,
    pub relationship: Option<String>,
    pub priority: Option<i16>,
    pub receives_attendance: Option<bool>,
    pub can_see_charges: Option<bool>,
    pub is_payer: Option<bool>,
}

/// The changes scheduled after today for the current links of one student (`student_id`) or one
/// guardian (`guardian_id`), at most one per link: the earliest pending period, compared with the
/// period in force, else the end date of the period in force. An empty period is never pending.
pub async fn scheduled_changes(
    tx: &impl GenericClient,
    student_id: Option<Uuid>,
    guardian_id: Option<Uuid>,
    on: NaiveDate,
) -> Result<Vec<ScheduledLinkChange>> {
    let sql = format!(
        "SELECT l.guardian_id, l.student_id, \
                p.starts_on, p.relationship::text, p.priority, p.receives_attendance, p.can_see_charges, p.is_payer, \
                l.relationship::text, l.priority, l.receives_attendance, l.can_see_charges, l.is_payer, l.ends_on \
           FROM public.guardian_links l \
           LEFT JOIN LATERAL ( \
                SELECT x.* FROM public.guardian_links x \
                 WHERE x.school_id = l.school_id AND x.guardian_id = l.guardian_id AND x.student_id = l.student_id \
                   AND x.starts_on > $3 AND (x.ends_on IS NULL OR x.ends_on > x.starts_on) \
                 ORDER BY x.starts_on, x.id LIMIT 1) p ON true \
          WHERE l.school_id = (SELECT app.current_school_id()) AND {} \
            AND ($1::uuid IS NULL OR l.student_id = $1) AND ($2::uuid IS NULL OR l.guardian_id = $2) \
            AND (p.id IS NOT NULL OR l.ends_on IS NOT NULL) \
          ORDER BY l.student_id, l.guardian_id",
        current_on!("$3")
    );
    let rows = tx
        .query_typed(
            &sql,
            &[
                (&student_id, Type::UUID),
                (&guardian_id, Type::UUID),
                (&on, Type::DATE),
            ],
        )
        .await?;
    rows.iter()
        .map(|r| {
            let pending: Option<NaiveDate> = r.try_get(2)?;
            let guardian_id: Uuid = r.try_get(0)?;
            let student_id: Uuid = r.try_get(1)?;
            match pending {
                Some(effective_on) => {
                    let differs = |new: Option<String>, old: String| new.filter(|n| *n != old);
                    let relationship = differs(r.try_get(3)?, r.try_get(8)?);
                    let priority: i16 = r.try_get(4)?;
                    let attendance: bool = r.try_get(5)?;
                    let charges: bool = r.try_get(6)?;
                    let payer: bool = r.try_get(7)?;
                    Ok(ScheduledLinkChange {
                        guardian_id,
                        student_id,
                        effective_on,
                        ends: false,
                        relationship,
                        priority: Some(priority).filter(|p| *p != r.get::<_, i16>(9)),
                        receives_attendance: Some(attendance)
                            .filter(|a| *a != r.get::<_, bool>(10)),
                        can_see_charges: Some(charges).filter(|c| *c != r.get::<_, bool>(11)),
                        is_payer: Some(payer).filter(|p| *p != r.get::<_, bool>(12)),
                    })
                }
                None => Ok(ScheduledLinkChange {
                    guardian_id,
                    student_id,
                    effective_on: r.try_get(13)?,
                    ends: true,
                    relationship: None,
                    priority: None,
                    receives_attendance: None,
                    can_see_charges: None,
                    is_payer: None,
                }),
            }
        })
        .collect()
}

/// One child of a guardian on the guardian's record (`GuardianChild`): the student with the current
/// link's relationship, number and flags. Archived students are included.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardianChildLink {
    pub student_id: Uuid,
    pub person_id: Uuid,
    pub school_number: String,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub status: String,
    /// The child's sex: the words of a status agree with it (FR-002).
    pub sex: domain::students::Sex,
    pub link_id: Uuid,
    pub relationship: String,
    pub priority: i16,
    pub receives_attendance: bool,
    pub can_see_charges: bool,
    pub is_payer: bool,
    pub starts_on: NaiveDate,
    pub link_verification: Option<DeskStamp>,
}

/// The students a guardian is linked to on `on`, with each current link: the guardian record's list.
pub async fn guardian_links_of(
    tx: &impl GenericClient,
    guardian_id: Uuid,
    on: NaiveDate,
) -> Result<Vec<GuardianChildLink>> {
    let sql = format!(
        "SELECT s.id, s.school_number, p.name_ar, p.name_latin, s.status::text, s.sex::text, \
                l.id, l.relationship::text, l.priority, l.receives_attendance, l.can_see_charges, l.is_payer, l.starts_on, \
                l.verified_at, l.verification_document::text, vp.name_ar, vp.name_latin, s.person_id \
           FROM public.guardian_links l \
           JOIN public.students s ON s.school_id = l.school_id AND s.id = l.student_id \
           JOIN public.persons p ON p.school_id = s.school_id AND p.id = s.person_id \
           LEFT JOIN public.memberships vm ON vm.school_id = l.school_id AND vm.id = l.verified_by \
           LEFT JOIN public.persons vp ON vp.school_id = vm.school_id AND vp.id = vm.person_id \
          WHERE l.school_id = (SELECT app.current_school_id()) AND l.guardian_id = $1 AND {} \
          ORDER BY (s.status IN ('withdrawn', 'graduated')), l.starts_on, p.name_search, s.id",
        current_on!("$2")
    );
    let rows = tx
        .query_typed(&sql, &[(&guardian_id, Type::UUID), (&on, Type::DATE)])
        .await?;
    rows.iter()
        .map(|r| {
            let sex: String = r.try_get(5)?;
            Ok(GuardianChildLink {
                student_id: r.try_get(0)?,
                person_id: r.try_get(17)?,
                school_number: r.try_get(1)?,
                name_ar: r.try_get(2)?,
                name_latin: r.try_get(3)?,
                status: r.try_get(4)?,
                sex: domain::students::Sex::parse(&sex)
                    .ok_or_else(|| crate::Error::Data(format!("unknown sex `{sex}`")))?,
                link_id: r.try_get(6)?,
                relationship: r.try_get(7)?,
                priority: r.try_get(8)?,
                receives_attendance: r.try_get(9)?,
                can_see_charges: r.try_get(10)?,
                is_payer: r.try_get(11)?,
                starts_on: r.try_get(12)?,
                link_verification: desk_stamp(
                    r.try_get(13)?,
                    r.try_get(14)?,
                    r.try_get(15)?,
                    r.try_get(16)?,
                ),
            })
        })
        .collect()
}

/// One linked child's profile read in a single SQL statement (plan.md Performance Goals: child
/// profile = 4 statements including BEGIN, begin_request and COMMIT). Returns `None` unless the
/// guardian person has a link to the student current on `on`.
#[derive(Clone, Debug)]
pub struct ChildProfileRow {
    pub record: crate::students::Record,
    pub link: LinkedChild,
    pub can_see_charges: bool,
    pub receives_attendance: bool,
    pub groups: serde_json::Value,
}

/// Reads the child's record, the guardian's current link flags and the child's group enrolments in
/// one statement, guarded by the active guardian link on `on`.
pub async fn child_profile(
    tx: &impl GenericClient,
    person_id: Uuid,
    student_id: Uuid,
    on: NaiveDate,
) -> Result<Option<ChildProfileRow>> {
    use crate::profile_photos::STUDENT_MEDIA_JOIN;
    let sql = format!(
        "SELECT s.id, s.person_id, s.school_number, p.name_ar, p.name_latin, s.sex::text, s.date_of_birth, \
                s.adult_learner, s.status::text, s.status_since, s.created_at, \
                l.relationship::text, l.is_payer, l.can_see_charges, l.receives_attendance, \
                coalesce(( \
                    SELECT jsonb_agg(jsonb_build_object( \
                        'id', e.id, 'group_id', e.group_id, 'group_label', gr.label, \
                        'programme_name', pr.name, 'starts_on', e.starts_on, \
                        'ends_on', e.ends_on, 'ended_reason', e.ended_reason \
                    ) ORDER BY e.starts_on DESC, gr.label, e.id) \
                    FROM public.group_enrolments e \
                    JOIN public.groups gr ON gr.school_id = e.school_id AND gr.id = e.group_id \
                    JOIN public.programmes pr ON pr.school_id = gr.school_id AND pr.id = gr.programme_id \
                    WHERE e.school_id = s.school_id AND e.student_id = s.id \
                ), '[]'::jsonb), CASE WHEN l.verified_at IS NOT NULL THEN photo.revision END, photo.sample \
           FROM public.guardian_links l \
           JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
           JOIN public.students s ON s.school_id = l.school_id AND s.id = l.student_id \
           JOIN public.persons p ON p.school_id = s.school_id AND p.id = s.person_id \
           {STUDENT_MEDIA_JOIN} \
          WHERE l.school_id = (SELECT app.current_school_id()) \
            AND g.person_id = $1 AND l.student_id = $2 AND {} \
          ORDER BY l.priority, l.starts_on, l.id LIMIT 1",
        current_on!("$3")
    );
    let rows = tx
        .query_typed(
            &sql,
            &[
                (&person_id, Type::UUID),
                (&student_id, Type::UUID),
                (&on, Type::DATE),
            ],
        )
        .await?;
    let Some(r) = rows.first() else {
        return Ok(None);
    };
    let sex_text: String = r.try_get(5)?;
    let status_text: String = r.try_get(8)?;
    let sex = domain::students::Sex::parse(&sex_text)
        .ok_or_else(|| crate::Error::Data(format!("unknown sex `{sex_text}`")))?;
    let status = domain::students::StudentStatus::parse(&status_text)
        .ok_or_else(|| crate::Error::Data(format!("unknown status `{status_text}`")))?;
    let name_ar: Option<String> = r.try_get(3)?;
    let name_latin: Option<String> = r.try_get(4)?;
    let is_payer: bool = r.try_get(12)?;
    let record = crate::students::Record {
        student_id: r.try_get(0)?,
        person_id: r.try_get(1)?,
        school_number: r.try_get(2)?,
        name_ar: name_ar.clone(),
        name_latin: name_latin.clone(),
        sex,
        date_of_birth: r.try_get(6)?,
        adult_learner: r.try_get(7)?,
        status,
        status_since: r.try_get(9)?,
        created_at: r.try_get(10)?,
        account: None,
        photo: crate::profile_photos::media_columns(r, 16, 17)?,
    };
    let link = LinkedChild {
        student_id: record.student_id,
        name_ar,
        name_latin,
        status: status_text,
        sex,
        relationship: r.try_get(11)?,
        is_payer,
    };
    Ok(Some(ChildProfileRow {
        record,
        link,
        can_see_charges: r.try_get(13)?,
        receives_attendance: r.try_get(14)?,
        groups: r.try_get(15)?,
    }))
}

/// The student record that belongs to a person, for a student's own home (feature 001 T060). The
/// caller still asks the policy (`student_owns_record`) before it shows anything. `None` for a
/// person who has no student record in the school.
pub async fn student_of_person(tx: &impl GenericClient, person_id: Uuid) -> Result<Option<Uuid>> {
    let rows = tx
        .query_typed(
            "SELECT s.id FROM public.students s \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.person_id = $1 \
              ORDER BY s.created_at, s.id LIMIT 1",
            &[(&person_id, Type::UUID)],
        )
        .await?;
    rows.first()
        .map(|r| r.try_get(0))
        .transpose()
        .map_err(Into::into)
}
