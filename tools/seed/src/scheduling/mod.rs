//! The 003 fixtures (feature 003): the school calendar, staff, groups and timetable, one step group
//! named `scheduling` (`seed fixtures --skip scheduling` leaves all of it out, so quickstart V1 can
//! build the calendar from nothing). Every name and date is invented; dates are relative to the day
//! of seeding, in each school's time zone, so the data never goes stale.
//!
//! Each file is added by its user story's seed task: `calendar` (T034), `staff` (T049), `groups` (T064)
//! and `timetable` (T090).

use tokio_postgres::Client;

use crate::Result;

pub mod calendar;
pub mod groups;
pub mod staff;
pub mod timetable;

/// The name of the step group, as `--skip` spells it.
pub const STEP: &str = "scheduling";

/// Loads the 003 fixtures into both schools. The schools and their people must exist. The published
/// timetables (`timetable`, T090) come only when asked for: `seed fixtures` and the devserver ask, the access
/// suites build their own timetables on an empty one.
pub async fn load(client: &mut Client, timetable: bool, app_url: Option<&str>) -> Result<()> {
    calendar::load(client, timetable).await?;
    staff::load(client).await?;
    groups::load(client).await?;
    if timetable {
        timetable::load(client, app_url).await?;
    }
    Ok(())
}
