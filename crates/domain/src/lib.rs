//! Pure business rules for Manbitna. No I/O: builds for native and `wasm32-unknown-unknown`.
//!
//! Feature 001 provides roles, permissions and the access policy. Date ranges across the project
//! are half-open `[starts_on, ends_on)`.

pub mod policy;
pub mod roles;

pub use policy::{
    Action, Actor, Decision, DenyAll, DenyReason, Member, Operator, RelationshipCheck,
    RelationshipProvider, Resource, can, can_with,
};
pub use roles::{Permission, Role, default_permissions};
