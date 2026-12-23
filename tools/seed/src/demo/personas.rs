//! The seven roles a visitor can enter as (data-model.md "Template content": Personas), and the
//! template's few roles and grants beside them.
//!
//! | key | who | what the role holds |
//! |---|---|---|
//! | `director` | the school's director | manage_roles, tuition and contact_visibility (the role defaults) |
//! | `administrator` | the desk administrator | contact_visibility |
//! | `finance_officer` | the finance officer, also the reception desk | tuition and card_scanning (027: scans student cards at the entrance, nothing of the roster) |
//! | `teacher` | a teacher with three groups | the teacher role |
//! | `guardian` | the mother of two enrolled children | the guardian role |
//! | `student` | a child of the oldest full-time class | the student role |
//! | `adult_learner` | the adult who is their own guardian | the student role |
//!
//! Each persona has an account `template.persona.<key>@demo.manbitna.invalid`. A copy rewrites it to
//! `persona.<n>.<copy>@demo.manbitna.invalid` (`n` is the sort below), and a visitor never types or sees
//! an address: no account is created from a typed address (research R5). One more role, a teacher whose
//! invitation is still pending, shows the people page its invited state; nobody can accept it.

use tokio_postgres::Transaction;

use super::groups::THIRD_A;
use super::people::{ADMINISTRATOR, DIRECTOR, FINANCE_OFFICER, TEACHER_1};
use super::{Account, Audit, Grant, Guardian, Ids, Link, Membership, Rows, SCHOOL};
use crate::Result;

/// The persona keys in entrance order; the position plus one is `demo_personas.sort`.
pub const KEYS: [&str; 7] = [
    "director",
    "administrator",
    "finance_officer",
    "teacher",
    "guardian",
    "student",
    "adult_learner",
];

/// The fictional token of the pending invitation (not a secret; no link is ever made from it).
pub const PENDING_TOKEN: &str = "demo-template-pending-invitation-token";
pub const PENDING_EMAIL: &str = "youssef.mourad@demo.manbitna.invalid";

pub fn build(r: &mut Rows, ids: &mut Ids) {
    let person_of_student = |r: &Rows, student: uuid::Uuid| r.students.iter().find(|s| s.id == student).map(|s| s.person);
    let people = [
        r.staff[DIRECTOR].person,
        r.staff[ADMINISTRATOR].person,
        r.staff[FINANCE_OFFICER].person,
        r.staff[TEACHER_1].person,
        r.guardian_persona.as_ref().map(|g| g.0).expect("the guardian persona is built with the families"),
        person_of_student(r, r.student_persona.expect("the student persona is built with the groups")).expect("a student"),
        person_of_student(r, r.adult_persona.expect("the adult learner is built with the families")).expect("a student"),
    ];
    let roles = ["director", "administrator", "finance_officer", "teacher", "guardian", "student", "student"];

    let mut director = None;
    for (i, key) in KEYS.iter().enumerate() {
        let account = Account { id: ids.id(), email: format!("template.persona.{key}@demo.manbitna.invalid") };
        let membership = Membership {
            id: ids.id(),
            person: people[i],
            account: Some(account.id),
            role: roles[i],
            status: "active",
            created_by: director,
        };
        if i == 0 {
            director = Some(membership.id);
            r.director = membership.id;
        }
        match *key {
            "administrator" => r.administrator = membership.id,
            "finance_officer" => r.finance_officer = membership.id,
            _ => {}
        }
        r.personas.push((key, membership.id, i16::try_from(i + 1).unwrap_or(1)));
        r.accounts.push(account);
        r.memberships.push(membership);
    }
    r.teacher_persona = Some(r.staff[TEACHER_1].id);
    teacher_is_also_a_guardian(r, ids);

    // Two fictional classmates have accounts for the demo. Visitors use the named student persona.
    let persona = r.student_persona.expect("the student persona");
    let class = r.groups[THIRD_A].id;
    let classmates: Vec<(uuid::Uuid, uuid::Uuid)> = r
        .enrolments
        .iter()
        .filter(|e| e.group == class && e.ends_on.is_none() && e.student != persona)
        .filter_map(|e| person_of_student(r, e.student).map(|person| (e.student, person)))
        .filter(|(_, person)| !r.memberships.iter().any(|m| m.person == *person))
        .take(2)
        .collect();
    for (n, (student, person)) in classmates.into_iter().enumerate() {
        let account = Account { id: ids.id(), email: format!("template.classmate.{}@demo.manbitna.invalid", n + 1) };
        let membership =
            Membership { id: ids.id(), person, account: Some(account.id), role: "student", status: "active", created_by: director };
        r.classmates.push((student, membership.id));
        r.accounts.push(account);
        r.memberships.push(membership);
    }

    // The director's role defaults (data-model.md of 001): salary_visibility is never a default.
    for permission in ["manage_roles", "tuition", "contact_visibility"] {
        r.grants.push(Grant { membership: r.director, permission, granted_by: None, reason: "role default" });
    }
    r.grants.push(Grant { membership: r.administrator, permission: "contact_visibility", granted_by: Some(r.director), reason: "desk administrator" });
    r.grants.push(Grant { membership: r.finance_officer, permission: "tuition", granted_by: Some(r.director), reason: "finance officer" });
    // 027: `Role` has no reception role, so the desk is a staff membership holding the scanning grant.
    r.grants.push(Grant { membership: r.finance_officer, permission: "card_scanning", granted_by: Some(r.director), reason: "reception desk" });

    // A teacher invited but not yet arrived.
    let invited = Membership {
        id: ids.id(),
        person: r.staff[TEACHER_1 + 5].person,
        account: None,
        role: "teacher",
        status: "invited",
        created_by: Some(r.director),
    };
    r.invitation = Some((ids.id(), invited.id, PENDING_EMAIL.to_string(), PENDING_TOKEN));
    let invitation_id = r.invitation.as_ref().map(|i| i.0).unwrap_or_default();
    r.memberships.push(invited);

    // The template's own history, for the audit page.
    let enrolled: Vec<uuid::Uuid> = r.students.iter().filter(|s| s.status == "enrolled").take(3).map(|s| s.id).collect();
    let withdrawn = r.students.iter().find(|s| s.status == "withdrawn").map(|s| s.id);
    let mut audit = vec![
        (88, "school.provisioned", "school", SCHOOL),
        (20, "invitation.created", "invitation", invitation_id),
        (14, "timetable.published", "timetable", r.timetable),
        (14, "calendar_exception.published", "calendar_exception", r.exceptions[0].id),
    ];
    audit.extend(enrolled.iter().enumerate().map(|(i, s)| (80 - i as i64, "student.enrolled", "student", *s)));
    audit.extend(withdrawn.map(|s| (45, "student.withdrawn", "student", s)));
    for (days_before, action, entity_type, entity_id) in audit {
        r.audit.push(Audit { id: ids.id(), days_before, action, entity_type, entity_id });
    }
}

/// 044 FR-023: the teacher persona is also the aunt and second guardian of a pupil, on the same account,
/// so that search shows two roles of one person.
fn teacher_is_also_a_guardian(r: &mut Rows, ids: &mut Ids) {
    let person = r.staff[TEACHER_1].person;
    let account = r.memberships.iter().find(|m| m.person == person && m.role == "teacher").and_then(|m| m.account);
    let (student, starts_on) = r
        .links
        .iter()
        .filter(|l| l.relationship == "mother" && l.ends_on.is_none())
        .filter(|l| !r.links.iter().any(|o| o.student == l.student && o.relationship != "mother"))
        .filter(|l| r.students.iter().any(|s| s.id == l.student && s.status == "enrolled"))
        .map(|l| (l.student, l.starts_on))
        .next()
        .expect("a pupil with one guardian");
    let guardian = Guardian { id: ids.id(), person, verified: true };
    r.links.push(Link { id: ids.id(), guardian: guardian.id, student, relationship: "aunt", priority: 2, attendance: true, charges: false, payer: false, starts_on, ends_on: None, verified: true });
    r.guardians.push(guardian);
    r.memberships.push(Membership { id: ids.id(), person, account, role: "guardian", status: "active", created_by: Some(r.director) });
}

pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    // The reviewer school (036) is written where the demo tables do not exist.
    let demo: bool = tx.query_one("SELECT to_regclass('public.demo_personas') IS NOT NULL", &[]).await?.get(0);
    if !demo {
        return Ok(());
    }
    for (key, membership, sort) in &r.personas {
        tx.execute(
            "INSERT INTO public.demo_personas (school_id, key, membership_id, sort) VALUES ($1, $2, $3, $4)",
            &[&SCHOOL, key, membership, sort],
        )
        .await?;
    }
    Ok(())
}
