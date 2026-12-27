//! Pure domain rules for school conversations (feature 031, FR-001–FR-011).

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use uuid::Uuid;

use crate::roles::Role;

pub const MAX_ROOM_NAME: usize = 80;
pub const MAX_ROOM_PURPOSE: usize = 300;
pub const MAX_POST_BODY: usize = 2_000;
pub const MAX_REASON: usize = 500;
pub const MAX_POLL_OPTION: usize = 120;
pub const MIN_POLL_OPTIONS: usize = 2;
pub const MAX_POLL_OPTIONS: usize = 6;
pub const MAX_CHANGE_PAGE: usize = 50;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConversationKind {
    NoticeDiscussion,
    GroupRoom,
    /// 054: two school members.
    Direct,
}

impl ConversationKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NoticeDiscussion => "notice_discussion",
            Self::GroupRoom => "group_room",
            Self::Direct => "direct",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "notice_discussion" => Some(Self::NoticeDiscussion),
            "group_room" => Some(Self::GroupRoom),
            "direct" => Some(Self::Direct),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConversationState {
    Active,
    Paused,
    Closed,
    Archived,
}

impl ConversationState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Closed => "closed",
            Self::Archived => "archived",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "paused" => Some(Self::Paused),
            "closed" => Some(Self::Closed),
            "archived" => Some(Self::Archived),
            _ => None,
        }
    }

    pub fn accepts_posts(self) -> bool {
        self == Self::Active
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PostKind {
    Message,
    Question,
    Answer,
    Poll,
    Correction,
}

impl PostKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Message => "message",
            Self::Question => "question",
            Self::Answer => "answer",
            Self::Poll => "poll",
            Self::Correction => "correction",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "message" => Some(Self::Message),
            "question" => Some(Self::Question),
            "answer" => Some(Self::Answer),
            "poll" => Some(Self::Poll),
            "correction" => Some(Self::Correction),
            _ => None,
        }
    }

    /// Per-conversation-kind post restriction (FR-003, FR-005).
    pub fn allowed_in(self, kind: ConversationKind) -> bool {
        match kind {
            ConversationKind::NoticeDiscussion => {
                matches!(self, Self::Question | Self::Answer | Self::Correction)
            }
            ConversationKind::GroupRoom => {
                matches!(self, Self::Message | Self::Poll | Self::Correction)
            }
            ConversationKind::Direct => self == Self::Message,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VoteKind {
    Useful,
    Like,
    Poll,
}

impl VoteKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Useful => "useful",
            Self::Like => "like",
            Self::Poll => "poll",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "useful" => Some(Self::Useful),
            "like" => Some(Self::Like),
            "poll" => Some(Self::Poll),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModerationAction {
    HidePost,
    PinPost,
    UnpinPost,
    Close,
    Reopen,
    Archive,
    AssignModerator,
    Correction,
}

impl ModerationAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::HidePost => "hide_post",
            Self::PinPost => "pin_post",
            Self::UnpinPost => "unpin_post",
            Self::Close => "close",
            Self::Reopen => "reopen",
            Self::Archive => "archive",
            Self::AssignModerator => "assign_moderator",
            Self::Correction => "correction",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "hide_post" => Some(Self::HidePost),
            "pin_post" => Some(Self::PinPost),
            "unpin_post" => Some(Self::UnpinPost),
            "close" => Some(Self::Close),
            "reopen" => Some(Self::Reopen),
            "archive" => Some(Self::Archive),
            "assign_moderator" => Some(Self::AssignModerator),
            "correction" => Some(Self::Correction),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum SegmentRule {
    AllStaff,
    TeachersOnly,
    GroupTeachers(Uuid),
    GroupGuardians(Uuid),
    CommitteeMember(Uuid),
    /// 047: the live supervisors of an activity.
    ActivitySupervisors(Uuid),
    /// 047: the guardians of an activity's participants.
    ActivityGuardians(Uuid),
}

impl SegmentRule {
    pub fn kind_str(&self) -> &'static str {
        match self {
            Self::AllStaff => "all_staff",
            Self::TeachersOnly => "teachers_only",
            Self::GroupTeachers(_) => "group_teachers",
            Self::GroupGuardians(_) => "group_guardians",
            Self::CommitteeMember(_) => "committee_member",
            Self::ActivitySupervisors(_) => "activity_supervisors",
            Self::ActivityGuardians(_) => "activity_guardians",
        }
    }

    pub fn group_id(&self) -> Option<Uuid> {
        match *self {
            Self::GroupTeachers(id) | Self::GroupGuardians(id) => Some(id),
            _ => None,
        }
    }

    pub fn activity_id(&self) -> Option<Uuid> {
        match *self {
            Self::ActivitySupervisors(id) | Self::ActivityGuardians(id) => Some(id),
            _ => None,
        }
    }

    pub fn membership_id(&self) -> Option<Uuid> {
        match *self {
            Self::CommitteeMember(id) => Some(id),
            _ => None,
        }
    }

    pub fn includes_guardians(&self) -> bool {
        matches!(self, Self::GroupGuardians(_) | Self::ActivityGuardians(_))
    }

    /// Whether `role` may include this segment kind when organising a room (FR-004, clarified 2026-12-16).
    /// Group-level remit for teachers is verified against live teaching assignments in the DB.
    pub fn permitted_for_organiser(&self, role: Role) -> bool {
        match role {
            Role::Director | Role::Administrator => true,
            Role::Teacher => matches!(
                self,
                Self::GroupTeachers(_) | Self::GroupGuardians(_) | Self::CommitteeMember(_)
            ),
            Role::FinanceOfficer | Role::Guardian | Role::Student => false,
        }
    }
}

pub fn canonicalise_segments(segments: &mut Vec<SegmentRule>) {
    segments.sort();
    segments.dedup();
}

pub fn valid_room_name(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty() && trimmed.chars().count() <= MAX_ROOM_NAME && !trimmed.contains('\0')
}

pub fn valid_room_purpose(value: &str) -> bool {
    let trimmed = value.trim();
    trimmed.chars().count() <= MAX_ROOM_PURPOSE && !trimmed.contains('\0')
}

pub fn valid_post_body(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty() && trimmed.chars().count() <= MAX_POST_BODY && !trimmed.contains('\0')
}

pub fn valid_reason(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty() && trimmed.chars().count() <= MAX_REASON && !trimmed.contains('\0')
}

pub fn normalise_poll_options(options: &[String]) -> Option<Vec<String>> {
    if !(MIN_POLL_OPTIONS..=MAX_POLL_OPTIONS).contains(&options.len()) {
        return None;
    }
    let mut out = Vec::with_capacity(options.len());
    let mut seen = Vec::with_capacity(options.len());
    for raw in options {
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.chars().count() > MAX_POLL_OPTION
            || trimmed.contains('\0')
        {
            return None;
        }
        let norm = arabic::normalise(trimmed);
        if seen.contains(&norm) {
            return None;
        }
        seen.push(norm);
        out.push(trimmed.to_string());
    }
    Some(out)
}

/// Author display rule (FR-006, clarified 2026-12-16):
/// Other guardians NEVER see a guardian's personal name — only the localised role label (`وليّ أمر`).
/// Authorised staff and moderators see `name · role_label`.
pub fn format_author_label(
    author_name: &str,
    author_role: Role,
    viewer_role: Role,
    guardian_role_label: &str,
) -> String {
    if author_role == Role::Guardian {
        if viewer_role == Role::Guardian {
            guardian_role_label.to_string()
        } else {
            format!("{author_name} · {guardian_role_label}")
        }
    } else {
        author_name.to_string()
    }
}

/// 054 FR-001 to FR-004: whether `from` may start a direct message to `to`. `teaches` is true when the
/// teacher of the pair teaches or covers today a pupil of the guardian. Once a conversation exists,
/// either direction holding lets both send (FR-005).
pub fn may_message(from: Role, to: Role, teaches: bool) -> bool {
    match from {
        Role::Director | Role::Administrator | Role::FinanceOfficer => to != Role::Student,
        Role::Teacher => match to {
            Role::Guardian => teaches,
            Role::Student => false,
            _ => true,
        },
        Role::Guardian | Role::Student => false,
    }
}

/// Whether `role` is allowed to enter shared school conversations (FR-004: adults only).
pub fn is_adult_conversation_role(role: Role) -> bool {
    role != Role::Student
}

/// Whether `role` can create a group chat room (FR-004, clarified 2026-12-16).
pub fn can_organise_room(role: Role) -> bool {
    matches!(role, Role::Director | Role::Administrator | Role::Teacher)
}

/// Scope-bound opaque change cursor (data-model.md "Ordering and recovery").
/// Binds school, role, membership, conversation, access_generation, and change_pos.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChangeCursor {
    pub school_id: Uuid,
    pub membership_id: Uuid,
    pub conversation_id: Uuid,
    pub role: Role,
    pub access_generation: i64,
    pub change_pos: i64,
}

impl ChangeCursor {
    pub fn payload_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(16 * 3 + 1 + 8 + 8);
        buf.extend_from_slice(self.school_id.as_bytes());
        buf.extend_from_slice(self.membership_id.as_bytes());
        buf.extend_from_slice(self.conversation_id.as_bytes());
        buf.push(role_byte(self.role));
        buf.extend_from_slice(&self.access_generation.to_be_bytes());
        buf.extend_from_slice(&self.change_pos.to_be_bytes());
        buf
    }

    pub fn encode(&self, mac16: [u8; 16]) -> String {
        let mut bytes = self.payload_bytes();
        bytes.extend_from_slice(&mac16);
        format!("c1.{}", URL_SAFE_NO_PAD.encode(bytes))
    }

    pub fn decode(token: &str) -> Option<(Self, [u8; 16])> {
        let rest = token.strip_prefix("c1.")?;
        let raw = URL_SAFE_NO_PAD.decode(rest).ok()?;
        if raw.len() != 81 {
            return None;
        }
        let school_id = Uuid::from_slice(&raw[0..16]).ok()?;
        let membership_id = Uuid::from_slice(&raw[16..32]).ok()?;
        let conversation_id = Uuid::from_slice(&raw[32..48]).ok()?;
        let role = byte_role(raw[48])?;
        let access_generation = i64::from_be_bytes(raw[49..57].try_into().ok()?);
        let change_pos = i64::from_be_bytes(raw[57..65].try_into().ok()?);
        if access_generation < 1 || change_pos < 0 {
            return None;
        }
        let mac: [u8; 16] = raw[65..81].try_into().ok()?;
        Some((
            Self {
                school_id,
                membership_id,
                conversation_id,
                role,
                access_generation,
                change_pos,
            },
            mac,
        ))
    }

    /// True only when the cursor belongs to this exact school, membership, role, conversation,
    /// and access generation. Any mismatch triggers a clean reset (`resetRequired: true`).
    pub fn matches_scope(
        &self,
        school_id: Uuid,
        membership_id: Uuid,
        role: Role,
        conversation_id: Uuid,
        access_generation: i64,
    ) -> bool {
        self.school_id == school_id
            && self.membership_id == membership_id
            && self.role == role
            && self.conversation_id == conversation_id
            && self.access_generation == access_generation
    }
}

fn role_byte(role: Role) -> u8 {
    match role {
        Role::Director => 1,
        Role::Administrator => 2,
        Role::FinanceOfficer => 3,
        Role::Teacher => 4,
        Role::Guardian => 5,
        Role::Student => 6,
    }
}

fn byte_role(byte: u8) -> Option<Role> {
    match byte {
        1 => Some(Role::Director),
        2 => Some(Role::Administrator),
        3 => Some(Role::FinanceOfficer),
        4 => Some(Role::Teacher),
        5 => Some(Role::Guardian),
        6 => Some(Role::Student),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guardian_attribution_masks_personal_name_from_other_guardians() {
        assert_eq!(
            format_author_label("أمينة حداد", Role::Guardian, Role::Guardian, "وليّ أمر"),
            "وليّ أمر"
        );
        assert_eq!(
            format_author_label("أمينة حداد", Role::Guardian, Role::Teacher, "وليّ أمر"),
            "أمينة حداد · وليّ أمر"
        );
        assert_eq!(
            format_author_label("سلمى مراد", Role::Teacher, Role::Guardian, "وليّ أمر"),
            "سلمى مراد"
        );
    }

    #[test]
    fn poll_options_enforce_count_and_arabic_dedup() {
        assert!(normalise_poll_options(&["أ".into()]).is_none());
        assert!(normalise_poll_options(&["الصباح".into(), "المساء".into()]).is_some());
        // Arabic letter variant dedup (ة vs ه)
        assert!(normalise_poll_options(&["المكتبة".into(), "المكتبه".into()]).is_none());
        let seven: Vec<String> = (1..=7).map(|n| format!("خيار {n}")).collect();
        assert!(normalise_poll_options(&seven).is_none());
    }

    #[test]
    fn cursor_roundtrip_and_scope_check() {
        let c = ChangeCursor {
            school_id: Uuid::from_u128(1),
            membership_id: Uuid::from_u128(2),
            conversation_id: Uuid::from_u128(3),
            role: Role::Teacher,
            access_generation: 4,
            change_pos: 19,
        };
        let encoded = c.encode([7u8; 16]);
        let (decoded, mac) = ChangeCursor::decode(&encoded).unwrap();
        assert_eq!(decoded, c);
        assert_eq!(mac, [7u8; 16]);
        assert!(decoded.matches_scope(c.school_id, c.membership_id, Role::Teacher, c.conversation_id, 4));
        assert!(!decoded.matches_scope(c.school_id, c.membership_id, Role::Guardian, c.conversation_id, 4));
        assert!(!decoded.matches_scope(c.school_id, c.membership_id, Role::Teacher, c.conversation_id, 5));
    }

    #[test]
    fn segment_permissions_respect_organiser_remit() {
        let g = Uuid::from_u128(9);
        assert!(SegmentRule::AllStaff.permitted_for_organiser(Role::Director));
        assert!(!SegmentRule::AllStaff.permitted_for_organiser(Role::Teacher));
        assert!(SegmentRule::GroupGuardians(g).permitted_for_organiser(Role::Teacher));
        assert!(SegmentRule::CommitteeMember(g).permitted_for_organiser(Role::Teacher));
        assert!(!SegmentRule::GroupGuardians(g).permitted_for_organiser(Role::Guardian));
        assert!(!SegmentRule::AllStaff.permitted_for_organiser(Role::Student));
    }

    #[test]
    fn may_message_follows_who_the_two_are() {
        use Role::*;
        for office in [Director, Administrator, FinanceOfficer] {
            for to in [Director, Administrator, FinanceOfficer, Teacher, Guardian] {
                assert!(may_message(office, to, false));
            }
            assert!(!may_message(office, Student, false));
        }
        assert!(may_message(Teacher, Teacher, false));
        assert!(may_message(Teacher, FinanceOfficer, false));
        assert!(may_message(Teacher, Guardian, true));
        assert!(!may_message(Teacher, Guardian, false));
        assert!(!may_message(Teacher, Student, true));
        for to in [Director, Teacher, Guardian, Student] {
            assert!(!may_message(Guardian, to, true));
            assert!(!may_message(Student, to, true));
        }
    }

    #[test]
    fn post_kinds_match_conversation_kind() {
        assert!(PostKind::Question.allowed_in(ConversationKind::NoticeDiscussion));
        assert!(PostKind::Answer.allowed_in(ConversationKind::NoticeDiscussion));
        assert!(!PostKind::Poll.allowed_in(ConversationKind::NoticeDiscussion));
        assert!(PostKind::Message.allowed_in(ConversationKind::GroupRoom));
        assert!(PostKind::Poll.allowed_in(ConversationKind::GroupRoom));
        assert!(!PostKind::Question.allowed_in(ConversationKind::GroupRoom));
    }
}
