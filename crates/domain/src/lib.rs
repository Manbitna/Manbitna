//! Pure business rules for Manbitna. No I/O: builds for native and `wasm32-unknown-unknown`.
//!
//! Feature 001 provides roles, permissions, the access policy and the rules of invitations, sign-in codes and sessions ([`auth`]), school settings ([`settings`]) and logo files ([`logo`]). Feature 002 adds the student
//! and family rules ([`students`]), phone numbers ([`phone`]), the spreadsheet import rules
//! ([`import`]) and the ports to other features ([`ports`]). Feature 003 adds the calendar rules
//! ([`calendar`]) and the staff, group and timetable rules ([`staff`], [`groups`], [`timetable`]).
//! Feature 004 adds the attendance, absence and cover rules ([`attendance`], [`absence`], [`cover`]) and the
//! events it emits to 005 ([`events`]).
//! Date ranges across the project are half-open `[starts_on, ends_on)`.

pub mod directories;
pub mod absence;
pub mod activities;
pub mod amount_words;
pub mod attendance;
pub mod auth;
pub mod calendar;
pub mod conversations;
pub mod cover;
pub mod directory_views;
pub mod events;
pub mod groups;
pub mod inbox;
pub mod inventory;
pub mod import;
pub mod logo;
pub mod message;
pub mod money;
pub mod notifications;
pub mod paper;
pub mod phone;
pub mod policy;
pub mod ports;
pub mod progress;
pub mod roles;
pub mod session_cancel;
pub mod staff;
pub mod settings;
pub mod students;
pub mod suggestions;
pub mod timetable;
pub mod timetable_change;
pub mod voice_lessons;
// 039 exceptional session
pub mod extra_sessions;
// 038 guardian presence request
pub mod presence;
// 040 behaviour notes
pub mod behaviour;
// 059 announced absence
pub mod pupil_absence;
// 044 Spotlight search and actions
pub mod spotlight;
pub mod spotlight_values;

pub use policy::{
    Action, Actor, Decision, DenyAll, DenyReason, GrantRequest, GrantRoute, Member, Operator,
    RelationshipCheck, RelationshipProvider, Resource, can, can_with, grant_route,
};
pub use roles::{Permission, Role, default_permissions};
