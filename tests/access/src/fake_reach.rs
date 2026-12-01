//! A test-only stand-in for teacher reach (feature 002 T026; extends the 001 harness, T032).
//!
//! `app.student_ids_in_reach(membership_id, on)` is a **stub** in 002's migration: it returns no
//! row for anyone, until feature 003 replaces it with teaching-assignment reach. The access tests
//! of 002 still need a teacher who *is* in reach of a student (a teacher with
//! `contact_visibility` sees a guardian's number only in reach), so [`with_fake_reach`] replaces
//! the function for one test.
//!
//! - It is never part of a migration or of shipped code: it lives in the test harness only.
//! - It replaces the function in the test's own throwaway database (every [`TestDb`] is created
//!   for one test and dropped with it), as the owner. The requests under test run on their own
//!   `manbitna_app` connections, which cannot see another transaction's uncommitted `CREATE OR
//!   REPLACE`, so the replacement is committed in that database and goes away with it.
//! - It **refuses to install itself once 003's `group_enrolments` table exists**: from then on the
//!   same assertions must run against 003's real reach and fixtures.

use uuid::Uuid;

use crate::TestDb;

/// Why [`with_fake_reach`] did not install the fake.
#[derive(Debug, PartialEq, Eq)]
pub enum FakeReachRefused {
    /// Feature 003 exists in this schema: use its real reach and fixtures.
    RealReachExists,
}

impl std::fmt::Display for FakeReachRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FakeReachRefused::RealReachExists => f.write_str(
                "group_enrolments exists: feature 003 supplies the real reach; run these assertions \
                 against its fixtures instead of the fake",
            ),
        }
    }
}

impl std::error::Error for FakeReachRefused {}

/// The SQL that replaces the function, for the given `(membership, students)` pairs. Any other
/// membership reaches nobody. Pure, so it is unit-tested without a database.
pub fn fake_reach_sql(reach: &[(Uuid, &[Uuid])]) -> String {
    let mut values = String::new();
    for (membership, students) in reach {
        for student in *students {
            if !values.is_empty() {
                values.push_str(", ");
            }
            // Uuid's Display is hexadecimal and dashes: nothing to escape.
            values.push_str(&format!("('{membership}'::uuid, '{student}'::uuid)"));
        }
    }
    let source = if values.is_empty() {
        "SELECT s.id FROM public.students s WHERE false".to_string()
    } else {
        format!(
            "SELECT s.id FROM public.students s \
              WHERE (p_membership_id, s.id) IN (VALUES {values})"
        )
    };
    format!(
        "CREATE OR REPLACE FUNCTION app.student_ids_in_reach(p_membership_id uuid, p_on date) \
         RETURNS SETOF uuid LANGUAGE sql STABLE AS $fake$ {source} $fake$"
    )
}

/// Makes `app.student_ids_in_reach` answer exactly `reach` in this test's database: each
/// membership reaches the students listed for it, every other membership reaches nobody. A later
/// call replaces the earlier one.
///
/// Returns an error, and changes nothing, when 003's `group_enrolments` table exists.
pub async fn with_fake_reach(db: &TestDb, reach: &[(Uuid, &[Uuid])]) -> Result<(), FakeReachRefused> {
    let real: bool = db
        .owner
        .query_one("SELECT to_regclass('public.group_enrolments') IS NOT NULL", &[])
        .await
        .expect("look for group_enrolments")
        .get(0);
    if real {
        return Err(FakeReachRefused::RealReachExists);
    }
    db.owner.batch_execute(&fake_reach_sql(reach)).await.expect("install the fake reach");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sql_lists_exactly_the_given_pairs() {
        let m = Uuid::from_u128(1);
        let (a, b) = (Uuid::from_u128(10), Uuid::from_u128(11));
        let sql = fake_reach_sql(&[(m, &[a, b])]);
        assert!(sql.contains(&format!("('{m}'::uuid, '{a}'::uuid)")));
        assert!(sql.contains(&format!("('{m}'::uuid, '{b}'::uuid)")));
        assert!(sql.starts_with("CREATE OR REPLACE FUNCTION app.student_ids_in_reach("));
        // No reach at all is a function that returns nothing, never an invalid empty VALUES list.
        assert!(fake_reach_sql(&[]).contains("WHERE false"));
        assert!(fake_reach_sql(&[(m, &[])]).contains("WHERE false"));
    }
}
