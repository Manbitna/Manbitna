//! The families of the template (data-model.md "Template content": Families): 57 families with 99
//! children, and an adult learner who is their own guardian, so 58 families and 100 students.
//!
//! Every case the product shows is there: siblings (families of two and three), single-guardian
//! families (one in five), twins whom the office has reviewed as distinct, a guardian with a pending
//! link change (the current link ends on a coming date and the next one starts the same day), a
//! withdrawn student with her status history, three applicants, and numbers that are not yet
//! verified. Names are drawn from `names` with the fixed-seed generator.

use chrono::NaiveDate;
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::names::{FAMILY, FEMALE_GIVEN, MALE_GIVEN, full};
use super::rng::Rng;
use super::{
    ANCHOR, ENROLLED_ON, Guardian, Ids, Link, Number, Person, Rows, SCHOOL, StatusChange, Student, day,
};
use crate::Result;

const FAMILIES: usize = 57;
/// Children by family, repeated; the last family has three, which makes 99.
const PATTERN: [usize; 7] = [2, 1, 2, 3, 1, 2, 1];
/// The family whose first child is a withdrawn student.
const WITHDRAWN_FAMILY: usize = 20;
/// The families whose first child is an applicant.
const APPLICANT_FAMILIES: [usize; 3] = [40, 41, 42];
/// The family of the twins (and of one guardian only).
const TWINS_FAMILY: usize = 2;
/// The family with a pending link change.
const PENDING_FAMILY: usize = 5;
/// The family where the father pays too, so a payment asks which parent (044 FR-016). The mother's
/// link comes first, so the charges stay hers.
const TWO_PAYERS_FAMILY: usize = 4;

/// The family whose mother was entered a second time with her younger child: the pair to merge (002
/// FR-026). The father pays, so no charge is hers.
const MOTHER_TWICE_FAMILY: usize = 23;

const WITHDRAWN_ON: NaiveDate = day(2026, 10, 15);
const APPLIED_ON: NaiveDate = day(2026, 11, 20);
const REASON_ENROLMENT: &str = "enrolment";

/// The reason on the ended link of the pending change.
pub const CHANGE_REASON: &str = "تغيير مجدول";

fn children(family: usize) -> usize {
    if family == FAMILIES - 1 { 3 } else { PATTERN[family % PATTERN.len()] }
}

pub fn build(r: &mut Rows, ids: &mut Ids, rng: &mut Rng) {
    let mut number = 0u32;
    let mut guardian_numbers = 0u32;
    for f in 0..FAMILIES {
        let family = *rng.pick(&FAMILY);
        let single = f % 5 == 2;

        let mut new_guardian = |r: &mut Rows, ids: &mut Ids, given: (&str, &str), form: &'static str| -> (Uuid, Uuid) {
            guardian_numbers += 1;
            let (ar, latin) = (format!("{} {}", given.0, family.0), format!("{} {}", given.1, family.1));
            let person = Person { id: ids.id(), name_ar: ar, name_latin: latin, form_of_address: Some(form) };
            let guardian = Guardian { id: ids.id(), person: person.id, verified: guardian_numbers % 4 != 1 };
            r.numbers.push(Number {
                person: person.id,
                e164: format!("+213555{:06}", 200_000 + guardian_numbers),
                verified: guardian_numbers % 4 != 3,
            });
            let ids_pair = (guardian.id, person.id);
            r.persons.push(person);
            r.guardians.push(guardian);
            ids_pair
        };
        let mother_name = *rng.pick(&FEMALE_GIVEN);
        let (mother, mother_person) = new_guardian(r, ids, mother_name, "f");
        let father = if single {
            None
        } else {
            let father_name = *rng.pick(&MALE_GIVEN);
            Some(new_guardian(r, ids, father_name, "m").0)
        };

        let mut first_of_family: Option<Uuid> = None;
        let mut first_dob: Option<NaiveDate> = None;
        let mut family_students = Vec::new();
        for k in 0..children(f) {
            let female = rng.below(2) == 0;
            let given = if female { *rng.pick(&FEMALE_GIVEN) } else { *rng.pick(&MALE_GIVEN) };
            let (ar, latin) = full(given, family);
            let dob = match (f == TWINS_FAMILY, first_dob) {
                (true, Some(d)) => d,
                _ => day(2014, 9, 1) + chrono::Duration::days(rng.below(2191) as i64),
            };
            first_dob.get_or_insert(dob);
            number += 1;
            // A child keeps `students.sex`: no form of address.
            let person = Person { id: ids.id(), name_ar: ar, name_latin: latin, form_of_address: None };
            let status = if k == 0 && APPLICANT_FAMILIES.contains(&f) {
                "applicant"
            } else if k == 0 && f == WITHDRAWN_FAMILY {
                "withdrawn"
            } else {
                "enrolled"
            };
            let status_since = match status {
                "applicant" => APPLIED_ON,
                "withdrawn" => WITHDRAWN_ON,
                _ => ENROLLED_ON,
            };
            let student = Student {
                id: ids.id(),
                person: person.id,
                number: format!("D26-{number:03}"),
                sex: if female { "female" } else { "male" },
                dob,
                adult: false,
                status,
                status_since,
            };
            // Status history: an applicant has one row; the others start enrolled; the withdrawn one
            // then leaves, with her reason.
            let first_on = if status == "applicant" { APPLIED_ON } else { ENROLLED_ON };
            r.changes.push(StatusChange {
                id: ids.id(),
                student: student.id,
                from: None,
                to: if status == "applicant" { "applicant" } else { "enrolled" },
                effective_on: first_on,
                reason: if status == "applicant" { "application" } else { REASON_ENROLMENT },
            });
            if status == "withdrawn" {
                r.changes.push(StatusChange {
                    id: ids.id(),
                    student: student.id,
                    from: Some("enrolled"),
                    to: "withdrawn",
                    effective_on: WITHDRAWN_ON,
                    reason: "انتقلت الأسرة إلى مدينة أخرى",
                });
            }

            // Links. The mother is first; the payer alternates between the parents by family.
            let starts_on = first_on;
            let mother = if f == MOTHER_TWICE_FAMILY && k == 1 {
                let (ar, latin) = full(mother_name, family);
                let copy = Person { id: ids.id(), name_ar: ar, name_latin: latin, form_of_address: Some("f") };
                let guardian = Guardian { id: ids.id(), person: copy.id, verified: false };
                let same = r.numbers.iter().find(|n| n.person == mother_person).map(|n| n.e164.clone()).unwrap_or_default();
                r.numbers.push(Number { person: copy.id, e164: same, verified: false });
                let id = guardian.id;
                r.persons.push(copy);
                r.guardians.push(guardian);
                id
            } else {
                mother
            };
            let mother_pays = father.is_none() || f % 2 == 0;
            let pending = f == PENDING_FAMILY && k == 0;
            let link = |guardian: Uuid, relationship: &'static str, priority: i16, attendance: bool, payer: bool,
                            starts_on: NaiveDate, ends_on: Option<NaiveDate>, ids: &mut Ids, r: &mut Rows| {
                r.links.push(Link {
                    id: ids.id(),
                    guardian,
                    student: student.id,
                    relationship,
                    priority,
                    attendance,
                    charges: payer,
                    payer,
                    starts_on,
                    ends_on,
                    verified: f % 4 != 1,
                });
            };
            if pending {
                // The current link ends in two weeks and the next one, with other flags, starts that day.
                let change_on = ANCHOR + chrono::Duration::days(14);
                link(mother, "mother", 1, true, mother_pays, starts_on, Some(change_on), ids, r);
                link(mother, "mother", 1, false, mother_pays, change_on, None, ids, r);
            } else {
                link(mother, "mother", 1, true, mother_pays, starts_on, None, ids, r);
            }
            if let Some(father) = father {
                link(father, "father", 2, f % 3 != 0, !mother_pays || f == TWO_PAYERS_FAMILY, starts_on, None, ids, r);
            }
            first_of_family.get_or_insert(student.id);
            family_students.push(student.id);
            r.persons.push(person);
            r.students.push(student);
        }
        if f == TWINS_FAMILY {
            let (a, b) = (family_students[0], family_students[1]);
            r.pairs.push(if a < b { (a, b) } else { (b, a) });
        }
        if f == APPLICANT_FAMILIES[0] {
            // The office entered the second child twice: the open application is a possible duplicate (046).
            let (p, s) = (r.persons.len() - 2, r.students.len() - 2);
            r.persons[p].name_ar = r.persons[p + 1].name_ar.clone();
            r.persons[p].name_latin = r.persons[p + 1].name_latin.clone();
            r.students[s].dob = r.students[s + 1].dob;
            r.students[s].sex = r.students[s + 1].sex;
        }
        if f == 0 {
            // The guardian persona: the mother of the first family, who has two enrolled children.
            r.guardian_persona = Some((mother_person, family_students.clone()));
        }
        r.families += 1;
    }

    // The adult learner: their own guardian, payer and recipient of attendance.
    number += 1;
    let person = Person { id: ids.id(), name_ar: "سامي بن عيسى".to_string(), name_latin: "Sami Benaissa".to_string(), form_of_address: Some("m") };
    let guardian = Guardian { id: ids.id(), person: person.id, verified: true };
    let student = Student {
        id: ids.id(),
        person: person.id,
        number: format!("D26-{number:03}"),
        sex: "male",
        dob: day(1992, 4, 10),
        adult: true,
        status: "enrolled",
        status_since: ENROLLED_ON,
    };
    r.changes.push(StatusChange {
        id: ids.id(),
        student: student.id,
        from: None,
        to: "enrolled",
        effective_on: ENROLLED_ON,
        reason: REASON_ENROLMENT,
    });
    r.links.push(Link {
        id: ids.id(),
        guardian: guardian.id,
        student: student.id,
        relationship: "self",
        priority: 1,
        attendance: true,
        charges: true,
        payer: true,
        starts_on: ENROLLED_ON,
        ends_on: None,
        verified: true,
    });
    r.numbers.push(Number { person: person.id, e164: "+213555300001".to_string(), verified: true });
    r.adult_persona = Some(student.id);
    r.persons.push(person);
    r.guardians.push(guardian);
    r.students.push(student);
    r.families += 1;
}

pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    let director = r.director;
    let s_ids: Vec<Uuid> = r.students.iter().map(|s| s.id).collect();
    let s_people: Vec<Uuid> = r.students.iter().map(|s| s.person).collect();
    let s_numbers: Vec<&str> = r.students.iter().map(|s| s.number.as_str()).collect();
    let s_sex: Vec<&str> = r.students.iter().map(|s| s.sex).collect();
    let s_dob: Vec<NaiveDate> = r.students.iter().map(|s| s.dob).collect();
    let s_adult: Vec<bool> = r.students.iter().map(|s| s.adult).collect();
    let s_status: Vec<&str> = r.students.iter().map(|s| s.status).collect();
    let s_since: Vec<NaiveDate> = r.students.iter().map(|s| s.status_since).collect();
    tx.execute(
        "INSERT INTO public.students (id, school_id, person_id, school_number, sex, date_of_birth, adult_learner, status, status_since, created_by) \
         SELECT s.id, $1, s.person, s.number, s.sex::text::sex_kind, s.dob, s.adult, s.status::text::student_status, s.since, $2 \
           FROM unnest($3::uuid[], $4::uuid[], $5::text[], $6::text[], $7::date[], $8::bool[], $9::text[], $10::date[]) \
                AS s(id, person, number, sex, dob, adult, status, since)",
        &[&SCHOOL, &director, &s_ids, &s_people, &s_numbers, &s_sex, &s_dob, &s_adult, &s_status, &s_since],
    )
    .await?;

    let c_ids: Vec<Uuid> = r.changes.iter().map(|c| c.id).collect();
    let c_students: Vec<Uuid> = r.changes.iter().map(|c| c.student).collect();
    let c_from: Vec<Option<&str>> = r.changes.iter().map(|c| c.from).collect();
    let c_to: Vec<&str> = r.changes.iter().map(|c| c.to).collect();
    let c_on: Vec<NaiveDate> = r.changes.iter().map(|c| c.effective_on).collect();
    let c_reason: Vec<&str> = r.changes.iter().map(|c| c.reason).collect();
    tx.execute(
        "INSERT INTO public.student_status_changes (id, school_id, student_id, from_status, to_status, effective_on, reason, changed_by) \
         SELECT c.id, $1, c.student, c.from_status::text::student_status, c.to_status::text::student_status, c.on_date, c.reason, $2 \
           FROM unnest($3::uuid[], $4::uuid[], $5::text[], $6::text[], $7::date[], $8::text[]) AS c(id, student, from_status, to_status, on_date, reason)",
        &[&SCHOOL, &director, &c_ids, &c_students, &c_from, &c_to, &c_on, &c_reason],
    )
    .await?;

    let g_ids: Vec<Uuid> = r.guardians.iter().map(|g| g.id).collect();
    let g_people: Vec<Uuid> = r.guardians.iter().map(|g| g.person).collect();
    tx.execute(
        "INSERT INTO public.guardians (id, school_id, person_id, created_by) \
         SELECT g.id, $1, g.person, $2 FROM unnest($3::uuid[], $4::uuid[]) AS g(id, person)",
        &[&SCHOOL, &director, &g_ids, &g_people],
    )
    .await?;
    // 057 US3: every second guardian without an account has an address, so a bulk invitation has people to
    // invite and people to skip.
    tx.execute(
        "UPDATE public.persons p SET email = ('parent' || o.n || '@example.test')::public.citext \
           FROM (SELECT g.person_id, row_number() OVER (ORDER BY g.id) AS n FROM public.guardians g \
                  WHERE g.school_id = $1 AND NOT EXISTS (SELECT 1 FROM public.memberships m \
                         WHERE m.school_id = g.school_id AND m.person_id = g.person_id)) o \
          WHERE p.id = o.person_id AND o.n % 2 = 0 AND p.email IS NULL",
        &[&SCHOOL],
    )
    .await?;
    let verified: Vec<Uuid> = r.guardians.iter().filter(|g| g.verified).map(|g| g.id).collect();
    tx.execute(
        "UPDATE public.guardians SET identity_verified_at = $2::text::timestamptz, identity_verified_by = $3, \
                identity_verification_document = 'id_card' WHERE id = ANY($1)",
        &[&verified, &"2026-08-31T10:00:00Z", &director],
    )
    .await?;

    let n_people: Vec<Uuid> = r.numbers.iter().map(|n| n.person).collect();
    let n_numbers: Vec<&str> = r.numbers.iter().map(|n| n.e164.as_str()).collect();
    tx.execute(
        "INSERT INTO public.contact_numbers (id, school_id, person_id, number_e164, starts_on, created_by) \
         SELECT app.uuid_v7(), $1, n.person, n.number, $2, $3 FROM unnest($4::uuid[], $5::text[]) AS n(person, number)",
        &[&SCHOOL, &ENROLLED_ON, &director, &n_people, &n_numbers],
    )
    .await?;
    let verified_people: Vec<Uuid> = r.numbers.iter().filter(|n| n.verified).map(|n| n.person).collect();
    tx.execute(
        "UPDATE public.contact_numbers SET verified_at = $2::text::timestamptz, verified_by = $3, verification_document = 'id_card' \
          WHERE person_id = ANY($1)",
        &[&verified_people, &"2026-08-31T10:00:00Z", &director],
    )
    .await?;

    let l_ids: Vec<Uuid> = r.links.iter().map(|l| l.id).collect();
    let l_guardians: Vec<Uuid> = r.links.iter().map(|l| l.guardian).collect();
    let l_students: Vec<Uuid> = r.links.iter().map(|l| l.student).collect();
    let l_rel: Vec<&str> = r.links.iter().map(|l| l.relationship).collect();
    let l_prio: Vec<i16> = r.links.iter().map(|l| l.priority).collect();
    let l_att: Vec<bool> = r.links.iter().map(|l| l.attendance).collect();
    let l_charges: Vec<bool> = r.links.iter().map(|l| l.charges).collect();
    let l_payer: Vec<bool> = r.links.iter().map(|l| l.payer).collect();
    let l_from: Vec<NaiveDate> = r.links.iter().map(|l| l.starts_on).collect();
    let l_to: Vec<Option<NaiveDate>> = r.links.iter().map(|l| l.ends_on).collect();
    let l_ended: Vec<Option<&str>> = r.links.iter().map(|l| l.ends_on.map(|_| CHANGE_REASON)).collect();
    tx.execute(
        "INSERT INTO public.guardian_links (id, school_id, guardian_id, student_id, relationship, priority, receives_attendance, \
                can_see_charges, is_payer, starts_on, ends_on, reason, ended_reason, ended_by, created_by) \
         SELECT l.id, $1, l.guardian, l.student, l.rel::text::guardian_relationship, l.prio, l.att, l.charges, l.payer, \
                l.from_on, l.to_on, 'enrolment', l.ended, CASE WHEN l.to_on IS NULL THEN NULL ELSE $2::uuid END, $2 \
           FROM unnest($3::uuid[], $4::uuid[], $5::uuid[], $6::text[], $7::int2[], $8::bool[], $9::bool[], $10::bool[], \
                       $11::date[], $12::date[], $13::text[]) \
                AS l(id, guardian, student, rel, prio, att, charges, payer, from_on, to_on, ended)",
        &[&SCHOOL, &director, &l_ids, &l_guardians, &l_students, &l_rel, &l_prio, &l_att, &l_charges, &l_payer, &l_from, &l_to, &l_ended],
    )
    .await?;
    let verified_links: Vec<Uuid> = r.links.iter().filter(|l| l.verified).map(|l| l.id).collect();
    tx.execute(
        "UPDATE public.guardian_links SET verified_at = $2::text::timestamptz, verified_by = $3, verification_document = 'id_card' \
          WHERE id = ANY($1)",
        &[&verified_links, &"2026-08-31T10:00:00Z", &director],
    )
    .await?;

    for (i, (a, b)) in r.pairs.iter().enumerate() {
        tx.execute(
            "INSERT INTO public.duplicate_candidates (id, school_id, student_a_id, student_b_id, basis, detected_via, status, reason, resolved_by) \
             VALUES (app.uuid_v7(), $1, $2, $3, 'name_dob', 'scan', 'distinct', $4, $5)",
            &[&SCHOOL, a, b, &format!("توأمان مختلفان {}", i + 1), &director],
        )
        .await?;
    }
    // The generated school numbers start at 1, so they never meet the `D26-…` of the template.
    tx.execute("INSERT INTO public.student_number_counters (school_id, next_value) VALUES ($1, 1)", &[&SCHOOL]).await?;
    Ok(())
}
