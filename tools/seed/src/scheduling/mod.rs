//! The 003 fixtures (feature 003): the school calendar, staff, groups and timetable, one step group
//! named `scheduling` (`seed fixtures --skip scheduling` leaves all of it out, so quickstart V1 can
//! build the calendar from nothing). Every name and date is invented; dates are relative to the day
//! of seeding, in each school's time zone, so the data never goes stale.
//!
//! Each file is added by its user story's seed task: `calendar` (T034) here; `staff`, `groups` and
//! `timetable` follow with theirs.

use tokio_postgres::Client;

use crate::Result;

pub mod calendar;

/// The name of the step group, as `--skip` spells it.
pub const STEP: &str = "scheduling";

/// Loads the 003 fixtures into both schools. The schools and their people must exist.
pub async fn load(client: &mut Client) -> Result<()> {
    calendar::load(client).await
}
