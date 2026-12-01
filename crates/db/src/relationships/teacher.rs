//! The teacher side of the relationships (feature 003; research R8): teaching-assignment reach.
//!
//! Will implement `teacher_reaches_group` and `teacher_reaches_student` of
//! `domain::RelationshipProvider`, next to 002's family side in `family.rs`. Both are read at the
//! date asked for, never at "now", so an ended assignment removes access at once. Empty until the
//! groups story; until then the trait's defaults deny.
