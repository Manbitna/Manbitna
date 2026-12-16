//! Guardian and student homes: what the web pages and the JSON API share (feature 001 T060, T061;
//! FR-015, FR-016; US3).
//!
//! Every answer here comes from the access policy asked through the family `RelationshipProvider`
//! (`crate::Relationships`), inside the request's transaction and on every request (FR-018):
//!
//! - a guardian lists and opens only the children the guardian's person is linked to today
//!   (`ViewChild`); an id that is not one of them is refused whether it exists or not, so a
//!   sibling or another payer's child is never discoverable (FR-015);
//! - the payer's statement needs `ViewChildCharges` (the link is the payer's, or may see charges);
//!   the attendance section needs the link's `receives_attendance`;
//! - a student sees the student record of their own person and nothing else (`ViewOwnRecord`).

use chrono::NaiveDate;
use db::context::Request;
use db::relationships::LinkedChild;
use db::students::Record;
use domain::{Action, Decision, RelationshipProvider, Resource, Role};
use uuid::Uuid;

use crate::Relationships;
use crate::page::member;

/// Why a record is not shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No relationship that allows it (403). Also the answer for an id that does not exist.
    Forbidden,
    /// The relationship holds but the record is gone (404): not reachable in practice.
    NotFound,
}

/// Whether the policy allows `action` on the student, for the request's actor.
pub async fn allows(req: &Request<'_>, action: Action, student_id: Uuid, today: NaiveDate) -> bool {
    let provider = Relationships::new(&req.tx);
    let actor = domain::Actor::Member(member(&req.actor));
    let resource = Resource::Student {
        school_id: req.actor.school_id,
        student_id,
    };
    domain::can_with(&actor, action, &resource, &provider, today).await == Decision::Allow
}

/// The children linked to the guardian today, in the order of the links. Empty for any other role.
pub async fn children(req: &Request<'_>, today: NaiveDate) -> db::Result<Vec<LinkedChild>> {
    if req.actor.role != Role::Guardian {
        return Ok(Vec::new());
    }
    db::relationships::guardian_children(&req.tx, req.actor.person_id, today).await
}

/// A child's page, with what the policy lets this guardian see on it.
pub struct Child {
    pub record: Record,
    /// Date of birth and sex.
    pub birth_sex: bool,
    /// The payer's statement (a payer, or a link that may see charges).
    pub statement: bool,
    /// The link receives attendance.
    pub attendance: bool,
    /// The relationship word's key and whether the link is the payer's.
    pub relationship: Option<LinkedChild>,
    /// The child's group enrolments as `GroupEnrolmentSummary` JSON, read in the same statement.
    pub groups: serde_json::Value,
    pub today: NaiveDate,
}

/// Link facts read once by `db::relationships::child_profile`, so `domain::can_with` decides every
/// permission without extra round trips.
struct ChildLinkSnapshot {
    person_id: Uuid,
    student_id: Uuid,
    can_see_charges: bool,
    receives_attendance: bool,
}

impl RelationshipProvider for ChildLinkSnapshot {
    async fn guardian_can_view_child(
        &self,
        person_id: Uuid,
        student_id: Uuid,
        _on: NaiveDate,
    ) -> bool {
        person_id == self.person_id && student_id == self.student_id
    }
    async fn guardian_can_see_charges(
        &self,
        person_id: Uuid,
        student_id: Uuid,
        _on: NaiveDate,
    ) -> bool {
        person_id == self.person_id && student_id == self.student_id && self.can_see_charges
    }
    async fn guardian_receives_attendance(
        &self,
        person_id: Uuid,
        student_id: Uuid,
        _on: NaiveDate,
    ) -> bool {
        person_id == self.person_id && student_id == self.student_id && self.receives_attendance
    }
}

/// Loads the child page in one SQL statement: the link predicate and the child data together.
/// Nothing of an unlinked child is returned (403).
pub async fn load_child(req: &Request<'_>, student_id: Uuid) -> db::Result<Result<Child, Refusal>> {
    if req.actor.role != Role::Guardian {
        return Ok(Err(Refusal::Forbidden));
    }
    let today = crate::students::today(req).await?;
    let Some(row) =
        db::relationships::child_profile(&req.tx, req.actor.person_id, student_id, today).await?
    else {
        return Ok(Err(Refusal::Forbidden));
    };
    let snapshot = ChildLinkSnapshot {
        person_id: req.actor.person_id,
        student_id,
        can_see_charges: row.link.is_payer || row.can_see_charges,
        receives_attendance: row.receives_attendance,
    };
    let actor = domain::Actor::Member(member(&req.actor));
    let resource = Resource::Student {
        school_id: req.actor.school_id,
        student_id,
    };
    if domain::can_with(&actor, Action::ViewChild, &resource, &snapshot, today).await
        != Decision::Allow
    {
        return Ok(Err(Refusal::Forbidden));
    }
    Ok(Ok(Child {
        birth_sex: domain::can_with(
            &actor,
            Action::ViewStudentBirthSex,
            &resource,
            &snapshot,
            today,
        )
        .await
            == Decision::Allow,
        statement: domain::can_with(
            &actor,
            Action::ViewChildCharges,
            &resource,
            &snapshot,
            today,
        )
        .await
            == Decision::Allow,
        attendance: row.receives_attendance,
        relationship: Some(row.link),
        record: row.record,
        groups: row.groups,
        today,
    }))
}

/// A student's own record, with what the policy lets them see on it.
pub struct Own {
    pub record: Record,
    pub birth_sex: bool,
    pub today: NaiveDate,
}

/// The student's own record, or `None` when the person has no student record or the policy does not
/// confirm that it is theirs. Only a student membership reaches this.
pub async fn load_own(req: &Request<'_>) -> db::Result<Option<Own>> {
    if req.actor.role != Role::Student {
        return Ok(None);
    }
    let today = crate::students::today(req).await?;
    let Some(student_id) =
        db::relationships::student_of_person(&req.tx, req.actor.person_id).await?
    else {
        return Ok(None);
    };
    if !allows(req, Action::ViewOwnRecord, student_id, today).await {
        return Ok(None);
    }
    let Some(record) = db::students::get(&req.tx, student_id).await? else {
        return Ok(None);
    };
    Ok(Some(Own {
        birth_sex: allows(req, Action::ViewStudentBirthSex, student_id, today).await,
        record,
        today,
    }))
}
