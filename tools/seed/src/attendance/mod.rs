//! The 004 fixtures (feature 004 T039 to T041; quickstart "Fixture additions"): the cast and the settings that
//! teacher absence, cover and student attendance need, on top of the 001, 002 and 003 fixtures. Loaded by
//! `seed fixtures --with-attendance` (and by the access suites' `attendance::start`), after the scheduling
//! step, and **idempotent**: a database that already holds the Sidr cover coordinator is left alone.
//!
//! 004 adds **no pupils, no groups and no staff of its own**: it uses 002's students and guardians and 003's
//! staff, groups and timetable. What it adds is people who sign in (accounts and memberships for staff and
//! family that 002 and 003 only named), the cover coordinator, and the per-school settings. Every name,
//! address and date is invented; dates are relative to the day of seeding in each school's time zone.
//!
//! ```text
//! مدرسة السدر   `daily`, release on submission, window 1 teaching day, cutoff 10:00 ([`sidr`])
//! مدرسة النور   `per_session`, office release, window 0, Europe/Paris, grace 15 ([`nour`])
//! ```

use tokio_postgres::Client;

use crate::Result;

pub mod nour;
pub mod sidr;

/// The name of the step, as the flag spells it (`--with-attendance`).
pub const STEP: &str = "attendance";

/// Fixed ids of the 004 fixtures, UUIDv7-shaped, in a range no other fixture uses.
pub mod ids {
    use uuid::Uuid;

    const fn id(n: u128) -> Uuid {
        Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0000 | (0xE_0000 + n))
    }

    // Sidr: the timetable manager, a teacher-role membership who is the cover coordinator.
    pub const ACCOUNT_SIDR_MANAGER: Uuid = id(0x01);
    pub const PERSON_SIDR_MANAGER: Uuid = id(0x02);
    pub const MEMBERSHIP_SIDR_MANAGER: Uuid = id(0x03);
    pub const COORDINATOR_SIDR: Uuid = id(0x04);
    // Sidr: 003's morning teacher and afternoon teacher sign in; the external substitute has no account.
    pub const ACCOUNT_SIDR_KHALED: Uuid = id(0x11);
    pub const MEMBERSHIP_SIDR_KHALED: Uuid = id(0x12);
    pub const ACCOUNT_SIDR_SAID: Uuid = id(0x13);
    pub const MEMBERSHIP_SIDR_SAID: Uuid = id(0x14);
    // Sidr: a student who signs in (the adult learner), and the guardian whose link ended.
    pub const ACCOUNT_SIDR_OMAR: Uuid = id(0x21);
    pub const MEMBERSHIP_SIDR_OMAR_STUDENT: Uuid = id(0x22);
    pub const ACCOUNT_SIDR_KHADIJA: Uuid = id(0x23);
    pub const MEMBERSHIP_SIDR_KHADIJA_GUARDIAN: Uuid = id(0x24);
    // Nour: its own cover coordinator is Yusuf's teacher membership (a coordinator holds a teacher
    // membership), designated by Nour's director.
    pub const COORDINATOR_NOUR: Uuid = id(0x31);
}

pub const SIDR_MANAGER_EMAIL: &str = "manager@sidr.example.test";
pub const SIDR_KHALED_EMAIL: &str = "khaled@sidr.example.test";
pub const SIDR_SAID_EMAIL: &str = "said@sidr.example.test";
pub const SIDR_OMAR_EMAIL: &str = "omar@sidr.example.test";
pub const SIDR_KHADIJA_EMAIL: &str = "khadija@sidr.example.test";

/// Loads the 004 fixtures into both schools (the 001 to 003 fixtures must be there, the scheduling step
/// included). Returns false when they were already loaded.
pub async fn load(client: &mut Client) -> Result<bool> {
    let loaded: bool = client
        .query_one(
            "SELECT EXISTS (SELECT FROM public.cover_coordinators WHERE school_id = $1)",
            &[&crate::ids::SIDR],
        )
        .await?
        .get(0);
    if loaded {
        return Ok(false);
    }
    let staff: i64 = client
        .query_one(
            "SELECT count(*) FROM public.staff WHERE school_id = $1",
            &[&crate::ids::SIDR],
        )
        .await?
        .get(0);
    if staff == 0 {
        return Err("the 004 fixtures need the 003 staff, groups and timetable (run `seed fixtures` without `--skip scheduling`)".into());
    }
    let tx = client.transaction().await?;
    sidr::load(&tx).await?;
    tx.commit().await?;
    let tx = client.transaction().await?;
    nour::load(&tx).await?;
    tx.commit().await?;
    Ok(true)
}
