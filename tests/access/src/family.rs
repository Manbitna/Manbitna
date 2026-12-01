//! Rows of the student and family tables for the 002 access suites (feature 002 T022-T026).
//!
//! The fixtures of `tools/seed` (T027) now hold the quickstart's families. [`seed_family`] still writes one small family into a school, as the
//! owner (row-level security has an owner policy; the harness's connection is the owner), so a
//! suite can put rows of **both** schools in every 002 tenant table before it looks for leaks.
//! Everything is invented. The full 002 fixtures (the Benali family and the rest of the quickstart
//! cast) are `tools/seed`'s, written by the user-story tasks.

use chrono::NaiveDate;
use tokio_postgres::Client;
use uuid::Uuid;

use crate::new_id;

/// A date, for the rows below and the suites that probe their boundaries.
pub fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).expect("a valid date")
}

/// The first day of every seeded period.
pub fn period_start() -> NaiveDate {
    date(2026, 9, 1)
}

/// The ids of one seeded family.
#[derive(Clone, Copy, Debug)]
pub struct FamilyRows {
    pub school: Uuid,
    /// The membership that created the rows.
    pub created_by: Uuid,
    pub student: Uuid,
    pub student_person: Uuid,
    /// A second student of the school, for the duplicate pair.
    pub other_student: Uuid,
    pub other_student_person: Uuid,
    pub guardian: Uuid,
    pub guardian_person: Uuid,
    /// The guardian's open link to `student`: mother, priority 1, payer, from [`period_start`].
    pub link: Uuid,
    /// The guardian's current number, from [`period_start`], unverified.
    pub number: Uuid,
    pub duplicate: Uuid,
}

/// Writes one family into `school` (as the owner): two students with their status history, a
/// guardian linked to the first, the guardian's number, a reviewed duplicate pair and the
/// school-number counter. `school_number` is the first student's; the second's is that plus `-2`.
pub async fn seed_family(
    owner: &Client,
    school: Uuid,
    created_by: Uuid,
    number_e164: &str,
    school_number: &str,
) -> FamilyRows {
    let rows = FamilyRows {
        school,
        created_by,
        student: new_id(),
        student_person: new_id(),
        other_student: new_id(),
        other_student_person: new_id(),
        guardian: new_id(),
        guardian_person: new_id(),
        link: new_id(),
        number: new_id(),
        duplicate: new_id(),
    };
    for (id, name_ar, name_latin) in [
        (rows.student_person, "أمين بن علي", "Amine Benali"),
        (rows.other_student_person, "أمين بن علي", "Amine Benali"),
        (rows.guardian_person, "فاطمة بن علي", "Fatima Benali"),
    ] {
        db::persons::insert_person(
            owner,
            school,
            &db::persons::NewPerson { id, name_ar: Some(name_ar), name_latin: Some(name_latin), email: None },
        )
        .await
        .expect("insert person");
    }

    let other_number = format!("{school_number}-2");
    for (student, person, number) in [
        (rows.student, rows.student_person, school_number),
        (rows.other_student, rows.other_student_person, other_number.as_str()),
    ] {
        owner
            .execute(
                "INSERT INTO students (id, school_id, person_id, school_number, sex, date_of_birth, status, status_since, created_by) \
                 VALUES ($1, $2, $3, $4, 'male', DATE '2015-03-02', 'enrolled', $5, $6)",
                &[&student, &school, &person, &number, &period_start(), &created_by],
            )
            .await
            .expect("insert student");
        owner
            .execute(
                "INSERT INTO student_status_changes (id, school_id, student_id, from_status, to_status, effective_on, reason, changed_by) \
                 VALUES ($1, $2, $3, NULL, 'enrolled', $4, 'enrolment', $5)",
                &[&new_id(), &school, &student, &period_start(), &created_by],
            )
            .await
            .expect("insert status change");
    }

    owner
        .execute(
            "INSERT INTO guardians (id, school_id, person_id, created_by) VALUES ($1, $2, $3, $4)",
            &[&rows.guardian, &school, &rows.guardian_person, &created_by],
        )
        .await
        .expect("insert guardian");
    owner
        .execute(
            "INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, is_payer, starts_on, reason, created_by) \
             VALUES ($1, $2, $3, $4, 'mother', 1, true, $5, 'enrolment', $6)",
            &[&rows.link, &school, &rows.guardian, &rows.student, &period_start(), &created_by],
        )
        .await
        .expect("insert link");
    owner
        .execute(
            "INSERT INTO contact_numbers (id, school_id, person_id, number_e164, starts_on, created_by) \
             VALUES ($1, $2, $3, $4, $5, $6)",
            &[&rows.number, &school, &rows.guardian_person, &number_e164, &period_start(), &created_by],
        )
        .await
        .expect("insert number");

    let (a, b) = if rows.student < rows.other_student {
        (rows.student, rows.other_student)
    } else {
        (rows.other_student, rows.student)
    };
    owner
        .execute(
            "INSERT INTO duplicate_candidates (id, school_id, student_a_id, student_b_id, basis, detected_via, status, reason, resolved_by) \
             VALUES ($1, $2, $3, $4, 'name_dob', 'scan', 'distinct', 'ولدان مختلفان', $5)",
            &[&rows.duplicate, &school, &a, &b, &created_by],
        )
        .await
        .expect("insert duplicate pair");
    owner
        .execute(
            "INSERT INTO student_number_counters (school_id, next_value) VALUES ($1, 3) \
             ON CONFLICT (school_id) DO UPDATE SET next_value = 3",
            &[&school],
        )
        .await
        .expect("insert counter");
    rows
}

/// Seeds the same family shape into both fixture schools, **with the same phone number**
/// (`+213555112233`) and the same school number, which the model allows: a number is not unique
/// across persons and a school number is unique per school only.
pub async fn seed_both_schools(owner: &Client) -> (FamilyRows, FamilyRows) {
    use seed::ids;
    let sidr = seed_family(owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, SHARED_NUMBER, "1001").await;
    let nour = seed_family(owner, ids::NOUR, ids::MEMBERSHIP_NOUR_DIRECTOR, SHARED_NUMBER, "1001").await;
    (sidr, nour)
}

/// The number registered in both schools by [`seed_both_schools`].
pub const SHARED_NUMBER: &str = "+213555990011";

/// Withdraws the fixture grant of `contact_visibility` that Sidr's desk administrator
/// (`seed::students::ids::MEMBERSHIP_SIDR_DESK`) holds (`tools/seed`, research R15), so a suite can
/// test the same administrator **without** it. Yusuf and Nour's administrator never had it.
pub async fn revoke_desk_grant(owner: &Client) {
    use seed::ids;
    owner
        .execute(
            "UPDATE permission_grants SET revoked_at = now(), revoked_by = $2, revoked_reason = 'test' \
              WHERE membership_id = $1 AND permission = 'contact_visibility' AND revoked_at IS NULL",
            &[&seed::students::ids::MEMBERSHIP_SIDR_DESK, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .expect("revoke the desk grant");
}
