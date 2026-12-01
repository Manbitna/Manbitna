//! Timetable rules (feature 003): slot validation, clash and warning types, and the pure reference
//! of the desired-session rule that `app.desired_sessions` implements in SQL (research R3, R4).
//!
//! Empty until the user-story tasks of feature 003 fill it. The budget this module will be tested
//! against is fixed now so it is not left implicit (research R4 and R14, pilot scale of plan.md):
//!
//! | Step | Expected rows | Round trips (including `BEGIN`, `begin_request` or `begin_job`, `COMMIT`) |
//! |---|---|---|
//! | Generation window (14 days), pilot school (about 150 sessions a week) | at most about 300 | 4 for a queue message (`BEGIN`, `begin_job`, one statement that runs the upsert and the withdraw of `app.desired_sessions`, `COMMIT`) |
//! | Generation window, a 100-group school | at most about 1,200 | 4 |
//! | Publish, first window synchronous | at most about 300 | about 9 in all, plus one queue batch send |
//! | Messages queued per publish | at most 8 for a 16-week term (one per further 14-day window) | one batch send |
//! | Daily catch-up | one message per school | one batch send, no reconcile work in the tick |
//!
//! A handler run touches one window and never more.
