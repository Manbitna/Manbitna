//! The access policy: `can(actor, action, resource)` (research R7).
//!
//! Defence in depth: row-level security isolates schools in the database; this module decides
//! inside a school. It is pure and deterministic. Facts that come from the database (the active
//! membership, its active grants, the operator's active support grant) are resolved by the caller
//! on every request and passed in the [`Actor`]; ended or expired rows are simply absent.
//!
//! Relationship-scoped actions (guardian to child, teacher to group, ...) cannot be decided
//! without data owned by features 002-004. `can` returns [`Decision::Defer`] for them with the
//! check to run; [`can_with`] runs it against a [`RelationshipProvider`]. Until a feature
//! implements the provider, [`DenyAll`] denies every relationship.

use chrono::NaiveDate;
use uuid::Uuid;

use crate::roles::{Permission, Role};

/// An active membership of a signed-in account in one school, with its active grants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub school_id: Uuid,
    pub membership_id: Uuid,
    pub person_id: Uuid,
    pub role: Role,
    /// Permission grants that are active now (not revoked, not past `ends_at`).
    pub grants: Vec<Permission>,
}

impl Member {
    pub fn has(&self, p: Permission) -> bool {
        self.grants.contains(&p)
    }
}

/// A platform operator. Has no standing access to school records (constitution II).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operator {
    /// The school for which this operator holds a support grant active now, if any.
    pub support_grant_school: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Actor {
    Member(Member),
    Operator(Operator),
}

/// What is being acted on. Every school resource names its school.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resource {
    /// The operator console (no school).
    Platform,
    /// A school as a whole (its settings, people, homes, audit).
    School(Uuid),
    Student {
        school_id: Uuid,
        student_id: Uuid,
    },
    Group {
        school_id: Uuid,
        group_id: Uuid,
    },
    /// A staff member's record (feature 003), named by the person it belongs to: the own-record
    /// rule compares it with the actor's person and needs no database fact.
    Staff {
        school_id: Uuid,
        person_id: Uuid,
    },
    /// A session, whose register feature 004 acts on (named by the session, the key of its register).
    Session {
        school_id: Uuid,
        session_id: Uuid,
    },
}

impl Resource {
    pub fn school_id(&self) -> Option<Uuid> {
        match *self {
            Resource::Platform => None,
            Resource::School(s)
            | Resource::Student { school_id: s, .. }
            | Resource::Group { school_id: s, .. }
            | Resource::Staff { school_id: s, .. }
            | Resource::Session { school_id: s, .. } => Some(s),
        }
    }
}

/// 001's actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    // Homes (resource: School). The home of a role needs that active role.
    ViewHome(Role),
    ViewInbox,
    // Family and student homes (resource: Student).
    ViewChild,
    ViewChildCharges,
    ViewOwnRecord,
    // Staff reach (resource: Group / Student).
    ViewRoster,
    ViewStudent,
    // School administration (resource: School). Director, or administrator, with `manage_roles`.
    ViewPeople,
    ManagePeople,
    ManageInvitations,
    ManageSettings,
    ManageCampuses,
    ManageMemberships,
    EndSessions,
    ManageGrants,
    ViewAudit,
    ManageSupportGrants,
    // Sensitive areas (resource: School).
    ViewFinanceHome,
    ViewTuition,
    /// A receipt (feature 006 receipts milestone, research R19): finance with the `tuition` grant. The
    /// payer reads their own through row-level security, never through `ViewChildCharges`.
    ViewReceipt,
    // Tuition writes (feature 006, research R8; resource: School). Each needs the `tuition` grant.
    /// Charges, opening balances, fee schedules, generation, payments, allocations, reversals and
    /// refunds. Every finance-capable role.
    RecordTuition,
    /// Discounts, waivers, cancellations and corrections. Every finance-capable role (006 FR-004:
    /// the administrator too, founder decision 2026-12-10); below the director, within the limit.
    AdjustCharges,
    /// An adjustment above the school's approval limit. The director only (006 FR-004).
    ApproveAboveLimit,
    /// The approval limit itself. The director or the finance officer (006 FR-004).
    ManageTuitionSettings,
    ViewSalary,
    ViewContacts,
    AnnounceCover,
    // Operator console.
    ViewOpsConsole,
    ViewSchoolMetadata,

    // Student and family records (feature 002, data-model.md "Access rules"). The directory
    // list, the writes, the import and the guardian search are decided on the school; the
    // fields of one record on the student, so that the relationship (reach, link, own record)
    // is checked for the actual student.
    /// Search and list students (resource: School). A teacher gets the list restricted to the
    /// students in reach by the query itself, a finance officer needs `tuition`; guardians and
    /// students reach their records through [`Action::ViewChild`] and [`Action::ViewOwnRecord`],
    /// never the directory.
    ListStudents,
    /// Name, school number and status of one student.
    ViewStudentIdentity,
    /// Date of birth and sex of one student (data minimisation, FR-002).
    ViewStudentBirthSex,
    /// A guardian's name, relationship and priority. A finance officer sees payers only, a
    /// guardian their own link only: the query narrows the rows, this action admits the caller.
    ViewGuardianNames,
    /// The link flags `receives_attendance`, `can_see_charges` and `is_payer`. A finance officer
    /// sees `is_payer` and `can_see_charges` only.
    ViewLinkFlags,
    /// A guardian's number, email and verified state ("contact").
    ViewGuardianContact,
    /// Call a guardian: the same rule as [`Action::ViewGuardianContact`].
    CallGuardian,
    /// Enrol, edit, change status, add, change, end and reorder links (resource: School).
    WriteStudents,
    /// Enter or change a number, and stamp it as verified (resource: School).
    ChangeContactNumber,
    /// Verify identity, relationship and payer role, where no number is involved (resource: School).
    VerifyDeskIdentity,
    /// Import a spreadsheet of students (resource: School). Numbers in it need the grant.
    ImportStudents,
    /// Review and resolve duplicate students (resource: School).
    ReviewDuplicates,
    /// Search guardians (resource: School).
    SearchGuardians,

    // Staff, groups and the weekly timetable (feature 003, spec FR-021, research R8). "Office" is
    // the director and the administrator. No action reads a pay field (FR-007): pay is feature
    // 007's, behind `ViewSalary`.
    /// Read the calendar: years, terms, holidays, programmes and rooms (resource: School). Office
    /// and teachers.
    ViewCalendar,
    /// Create and change academic years and terms (resource: School). Office.
    ManageCalendar,
    /// Create, rename, enable and disable programmes and set their teaching days (resource: School).
    ManageProgrammes,
    /// Create, rename and archive rooms (resource: School).
    ManageRooms,
    /// The school inventory: read and change equipment (feature 021 FR-008; resource: School). Office.
    ManageInventory,
    /// Draft, change, discard and withdraw holidays and closures (resource: School).
    ManageCalendarExceptions,
    /// Create, clone, edit, check and discard timetable drafts (resource: School).
    ManageTimetable,
    /// Read a draft timetable and a draft of one-off changes (resource: School). Office only: a
    /// teacher, a student and a guardian never see a draft.
    ViewDraftTimetable,
    /// Publish and withdraw a timetable version (resource: School).
    PublishTimetable,
    /// Draft, discard and cancel session changes (resource: School).
    ManageSessionChanges,
    /// Publish a set of one-off changes and exceptions (resource: School).
    PublishChanges,
    /// List and search the staff directory (resource: School). Office only.
    ViewStaffDirectory,
    /// Add, change and end staff and edit their availability (resource: School).
    ManageStaff,
    /// One staff record (resource: Staff): office, and the person's own record for anyone who works
    /// at the school; a teacher never reads a colleague's.
    ViewStaffRecord,
    /// A staff member's phone number (resource: Staff): the holder of `contact_visibility`, and
    /// always the person themselves.
    ViewStaffContact,
    /// List groups and their rosters (resource: School). Office; a teacher reaches one roster at a
    /// time through [`Action::ViewRoster`].
    ViewGroups,
    /// Create and change groups and their teaching assignments (resource: School).
    ManageGroups,
    /// Add, end and transfer group enrolments (resource: School).
    ManageEnrolments,
    /// Read every published session and the published timetables: the office's today and week
    /// (resource: School).
    ViewSchedule,
    /// A teacher's own timetable: only their own sessions, the query narrows by person (resource:
    /// School). Teachers only.
    ViewOwnSchedule,
    /// A student's schedule (resource: Student): the office, the guardian linked to the child, the
    /// student themselves, and a teacher of one of the student's current groups (feature 019).
    ViewChildSchedule,
    /// One group's published week (resource: Group, feature 019): the office, and a teacher with a
    /// current teaching assignment to the group. Cover gives no reach.
    ViewGroupSchedule,

    // Teacher absence, cover and student attendance (feature 004, research R7, R10). "Office" is the
    // director and the administrator; the cover coordinator is a teacher-role membership designated in
    // the settings, who gets the cover desk and nothing else.
    /// Open the roster of a session (resource: Session): the office, the teacher of record (planned or
    /// substitute) and a teacher with a teaching assignment to the group, who may read but not write.
    OpenRoster,
    /// Take, change and submit a register (resource: Session): the office, and the teacher of record
    /// while the correction window is open (or the substitute who submitted it, until it closes).
    WriteRegister,
    /// Correct a mark of a submitted register, with a reason (resource: Session): the teacher of record
    /// inside the window; the office at any time.
    CorrectMark,
    /// Change `absent` to `excused` by correction (resource: Session): the director always, the other
    /// roles only when `excuse_conversion_roles` lists them (FR-025).
    ConvertToExcused,
    /// Submit a register after its correction window, with a reason (resource: Session). Office only.
    SubmitLate,
    /// Release a register to families (resource: Session). Office only.
    ReleaseRegister,
    /// Remind the teacher of record of an outstanding register (resource: Session). Office only.
    RemindTeacher,
    /// Report an absence, or enter one on a teacher's behalf (resource: School): teachers and the office.
    ReportAbsence,
    /// Confirm a reported absence (resource: School): the cover desk.
    ConfirmAbsence,
    /// Amend a confirmed absence, with a reason (resource: School): the office, not the coordinator.
    AmendAbsence,
    /// See the absences and the sessions they affect (resource: School): the cover desk.
    CoverDesk,
    /// Decide cover for an affected session (resource: School): the cover desk.
    DecideCover,
    /// A child's attendance (resource: Student): the office, the guardian linked to the child by a
    /// current link, the pupil themselves, and a teacher who reaches the pupil. Only released marks reach
    /// a family: the data layer narrows the rows.
    ViewChildAttendance,
    /// Start a call to a guardian from an absence entry (resource: Student): the office, with
    /// `contact_visibility`.
    StartContactAttempt,
    /// The attendance settings and the cover coordinator (resource: School): the office.
    ManageAttendanceSettings,

    // Student progress and Qur'an learning (feature 029, FR-020 to FR-022).
    /// A pupil's learning records (resource: Student): the office, the guardian linked to the child,
    /// the pupil themselves, and a teacher assigned to one of the pupil's groups. Cover gives no reach.
    /// On a group, its roster of results: the office and the teachers assigned to it.
    ViewProgress,
    /// Record and correct lessons and practice (resource: Student): assigned teachers only, never cover
    /// and never the office by its role.
    RecordProgress,
    /// Set a pupil's learning unit (resource: Student): assigned teachers, the director and the
    /// administrator (FR-017, FR-022).
    SetLearningUnit,
    /// A pupil's goals (029 FR-029).
    SetProgressGoals,
    /// The school's deduction per unexcused day (resource: School): the director and the administrator.
    ManageProgressSettings,
}

impl Action {
    fn is_admin(self) -> bool {
        use Action::*;
        matches!(
            self,
            ViewPeople
                | ManagePeople
                | ManageInvitations
                | ManageSettings
                | ManageCampuses
                | ManageMemberships
                | EndSessions
                | ManageGrants
                | ViewAudit
                | ManageSupportGrants
        )
    }

    /// Reads an operator may perform under an active support grant. Never writes, never
    /// grants, never salary, tuition or phone numbers.
    fn operator_read_under_grant(self) -> bool {
        use Action::*;
        matches!(self, ViewPeople | ViewAudit | ViewStudent | ViewRoster)
    }
}

/// The facts of a permission grant that is being created, as the policy judges them
/// ([`grant_route`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrantRequest {
    pub permission: Permission,
    /// The grant is scoped to one group (`scope.group_id`).
    pub scoped_to_group: bool,
    /// The grant has an end (`ends_at`).
    pub has_end: bool,
}

/// How a grant creation is authorised (data-model.md `Permission grant.granted_by`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrantRoute {
    /// The creator is the director, or an administrator, holding `manage_roles`.
    ManageRoles,
    /// The cover-desk exception: a `cover_announcements` grant scoped to one group with an end,
    /// created through feature 004's cover decision by the director, an administrator or the
    /// current cover coordinator, none of whom needs `manage_roles` for it.
    CoverDesk,
}

impl GrantRoute {
    /// The value written to the audit trail (`route`).
    pub fn as_str(self) -> &'static str {
        match self {
            GrantRoute::ManageRoles => "manage_roles",
            GrantRoute::CoverDesk => "cover_desk",
        }
    }
}

/// Who may create this grant, and by which route. Every grant needs `manage_roles`, except the
/// cover-desk exception: `cover_announcements`, scoped to one group, with an end, created by the
/// director, an administrator or the current cover coordinator (`is_cover_coordinator`, decided by
/// feature 004's [`RelationshipProvider`]; always false until 004 exists).
///
/// An operator never creates a grant, with or without a support grant.
pub fn grant_route(
    actor: &Actor,
    request: &GrantRequest,
    is_cover_coordinator: bool,
) -> Result<GrantRoute, DenyReason> {
    let Actor::Member(m) = actor else {
        return Err(DenyReason::WrongResource);
    };
    if m.role.is_office() && m.has(Permission::ManageRoles) {
        return Ok(GrantRoute::ManageRoles);
    }
    let cover_shaped = request.permission == Permission::CoverAnnouncements
        && request.scoped_to_group
        && request.has_end;
    let cover_desk = m.role.is_office() || is_cover_coordinator;
    if cover_shaped && cover_desk {
        return Ok(GrantRoute::CoverDesk);
    }
    Err(if m.role.is_office() && !cover_shaped {
        DenyReason::MissingGrant(Permission::ManageRoles)
    } else {
        DenyReason::RoleNotAllowed
    })
}

/// A relationship fact to confirm before allowing (implemented by features 002-004).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelationshipCheck {
    GuardianCanViewChild {
        person_id: Uuid,
        student_id: Uuid,
    },
    GuardianCanSeeCharges {
        person_id: Uuid,
        student_id: Uuid,
    },
    StudentOwnsRecord {
        person_id: Uuid,
        student_id: Uuid,
    },
    TeacherReachesGroup {
        person_id: Uuid,
        group_id: Uuid,
    },
    TeacherReachesStudent {
        person_id: Uuid,
        student_id: Uuid,
    },
    /// The student is in a group the person teaches: a teaching assignment, never cover (feature 029).
    TeacherTeachesStudent {
        person_id: Uuid,
        student_id: Uuid,
    },
    /// The person has a teaching assignment to the group, never cover (feature 029).
    TeacherTeachesGroup {
        person_id: Uuid,
        group_id: Uuid,
    },
    /// The membership may write the register of the session now (feature 004): it is the teacher of
    /// record while the correction window is open, or the person who submitted it, until the window closes.
    RegisterWriter {
        membership_id: Uuid,
        session_id: Uuid,
    },
    /// The membership may read the register of the session: a writer, or a teacher with a teaching
    /// assignment to its group.
    RegisterReader {
        membership_id: Uuid,
        session_id: Uuid,
    },
    /// The membership is the cover coordinator now.
    CoverCoordinator {
        membership_id: Uuid,
    },
    /// The role may convert `absent` to `excused` in this school (the setting), and, for a teacher, is a
    /// writer of this register.
    ExcuseConversion {
        membership_id: Uuid,
        session_id: Uuid,
        role: Role,
    },
}

impl RelationshipCheck {
    pub async fn evaluate<P: RelationshipProvider>(self, p: &P, on: NaiveDate) -> bool {
        match self {
            Self::GuardianCanViewChild {
                person_id,
                student_id,
            } => p.guardian_can_view_child(person_id, student_id, on).await,
            Self::GuardianCanSeeCharges {
                person_id,
                student_id,
            } => p.guardian_can_see_charges(person_id, student_id, on).await,
            Self::StudentOwnsRecord {
                person_id,
                student_id,
            } => p.student_owns_record(person_id, student_id).await,
            Self::TeacherReachesGroup {
                person_id,
                group_id,
            } => p.teacher_reaches_group(person_id, group_id, on).await,
            Self::TeacherReachesStudent {
                person_id,
                student_id,
            } => p.teacher_reaches_student(person_id, student_id, on).await,
            Self::TeacherTeachesStudent {
                person_id,
                student_id,
            } => p.teacher_teaches_student(person_id, student_id, on).await,
            Self::TeacherTeachesGroup {
                person_id,
                group_id,
            } => p.teacher_teaches_group(person_id, group_id, on).await,
            Self::RegisterWriter {
                membership_id,
                session_id,
            } => p.can_write_register(membership_id, session_id, on).await,
            Self::RegisterReader {
                membership_id,
                session_id,
            } => p.can_read_register(membership_id, session_id, on).await,
            Self::CoverCoordinator { membership_id } => {
                p.is_cover_coordinator(membership_id, on).await
            }
            Self::ExcuseConversion {
                membership_id,
                session_id,
                role,
            } => {
                p.can_convert_to_excused(membership_id, role, session_id, on)
                    .await
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DenyReason {
    /// The resource belongs to another school than the actor's membership.
    OtherSchool,
    /// The active role does not allow this action.
    RoleNotAllowed,
    /// A required permission grant is missing.
    MissingGrant(Permission),
    /// A relationship that must be verified does not hold.
    NoRelationship,
    /// An operator has no active support grant for this school.
    NoSupportGrant,
    /// The action does not apply to this kind of resource.
    WrongResource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny(DenyReason),
    /// Allowed only if the relationship holds; ask a [`RelationshipProvider`].
    Defer(RelationshipCheck),
}

impl Decision {
    pub fn is_allowed(&self) -> bool {
        matches!(self, Decision::Allow)
    }
}

/// Relationship facts owned by features 002 (guardians, students), 003 (teaching assignments)
/// and 004 (cover). Every method denies by default, so nothing is reachable until a feature
/// implements it. `on` is the date the check applies to; date ranges are half-open
/// `[starts_on, ends_on)`. Ids are those of persons and records of one school: the
/// implementation runs inside that school's request context.
///
/// Listing queries (`guardian_children`, `guardians_of`, `payers_of`) belong to the db layer.
#[allow(async_fn_in_trait, unused_variables)]
pub trait RelationshipProvider {
    /// Guardian to child: the guardian is linked to the student on `on`.
    async fn guardian_can_view_child(
        &self,
        person_id: Uuid,
        student_id: Uuid,
        on: NaiveDate,
    ) -> bool {
        false
    }
    /// Whether that guardian is a payer who can see the student's charges.
    async fn guardian_can_see_charges(
        &self,
        person_id: Uuid,
        student_id: Uuid,
        on: NaiveDate,
    ) -> bool {
        false
    }
    /// Whether that guardian receives the student's attendance.
    async fn guardian_receives_attendance(
        &self,
        person_id: Uuid,
        student_id: Uuid,
        on: NaiveDate,
    ) -> bool {
        false
    }
    /// Student to own record.
    async fn student_owns_record(&self, person_id: Uuid, student_id: Uuid) -> bool {
        false
    }
    /// Teacher to group: a current teaching or cover assignment.
    async fn teacher_reaches_group(&self, person_id: Uuid, group_id: Uuid, on: NaiveDate) -> bool {
        false
    }
    /// Teacher to student: the student is in a group the teacher reaches.
    async fn teacher_reaches_student(
        &self,
        person_id: Uuid,
        student_id: Uuid,
        on: NaiveDate,
    ) -> bool {
        false
    }
    /// Teacher to student through a teaching assignment only (feature 029 FR-021): cover does not count.
    async fn teacher_teaches_student(
        &self,
        person_id: Uuid,
        student_id: Uuid,
        on: NaiveDate,
    ) -> bool {
        false
    }
    /// Teacher to group through a teaching assignment only (feature 029 FR-021): cover does not count.
    async fn teacher_teaches_group(&self, person_id: Uuid, group_id: Uuid, on: NaiveDate) -> bool {
        false
    }
    /// Whether the membership is the cover coordinator on `on` (feature 004, research R10). The
    /// designation belongs to one membership, so a person who is also a guardian gets nothing in that role.
    async fn is_cover_coordinator(&self, membership_id: Uuid, on: NaiveDate) -> bool {
        false
    }
    /// Whether the membership may write the register of a session (feature 004, research R7): it is the
    /// teacher of record (the planned teacher, or the substitute while the assignment is active) while
    /// the correction window is open, or the person who submitted the register, until the window closes.
    async fn can_write_register(
        &self,
        membership_id: Uuid,
        session_id: Uuid,
        on: NaiveDate,
    ) -> bool {
        false
    }
    /// Whether the membership may read the register of a session: a writer, or a teacher with a current
    /// teaching assignment to its group.
    async fn can_read_register(
        &self,
        membership_id: Uuid,
        session_id: Uuid,
        on: NaiveDate,
    ) -> bool {
        false
    }
    /// Whether `role` may convert `absent` to `excused` here: the role is in the school's
    /// `excuse_conversion_roles`, and a teacher is also a writer of this register.
    async fn can_convert_to_excused(
        &self,
        membership_id: Uuid,
        role: Role,
        session_id: Uuid,
        on: NaiveDate,
    ) -> bool {
        false
    }
}

/// The provider used until features 002-004 exist: denies every relationship.
#[derive(Clone, Copy, Debug, Default)]
pub struct DenyAll;

impl RelationshipProvider for DenyAll {}

/// Decide whether `actor` may perform `action` on `resource`. Pure; see the module docs.
pub fn can(actor: &Actor, action: Action, resource: &Resource) -> Decision {
    match actor {
        Actor::Operator(op) => can_operator(op, action, resource),
        Actor::Member(m) => can_member(m, action, resource),
    }
}

/// [`can`], then resolve a [`Decision::Defer`] against the provider.
pub async fn can_with<P: RelationshipProvider>(
    actor: &Actor,
    action: Action,
    resource: &Resource,
    provider: &P,
    on: NaiveDate,
) -> Decision {
    match can(actor, action, resource) {
        Decision::Defer(check) => {
            if check.evaluate(provider, on).await {
                Decision::Allow
            } else {
                Decision::Deny(DenyReason::NoRelationship)
            }
        }
        other => other,
    }
}

fn can_operator(op: &Operator, action: Action, resource: &Resource) -> Decision {
    use Action::*;
    match (action, resource) {
        // Setup and service status only: no records.
        (ViewOpsConsole, Resource::Platform) => Decision::Allow,
        (ViewSchoolMetadata, Resource::School(_)) => Decision::Allow,
        (ViewOpsConsole, _) | (ViewSchoolMetadata, _) => Decision::Deny(DenyReason::WrongResource),
        (a, r) => match r.school_id() {
            Some(school)
                if op.support_grant_school == Some(school) && a.operator_read_under_grant() =>
            {
                Decision::Allow
            }
            Some(school) if op.support_grant_school == Some(school) => {
                Decision::Deny(DenyReason::RoleNotAllowed)
            }
            _ => Decision::Deny(DenyReason::NoSupportGrant),
        },
    }
}

fn can_member(m: &Member, action: Action, resource: &Resource) -> Decision {
    use Action::*;
    use Decision::{Allow, Deny};
    let Some(school) = resource.school_id() else {
        return Deny(DenyReason::WrongResource); // console actions are for operators
    };
    if school != m.school_id {
        return Deny(DenyReason::OtherSchool);
    }
    let role = m.role;
    let need = |p: Permission| {
        if m.has(p) {
            Allow
        } else {
            Deny(DenyReason::MissingGrant(p))
        }
    };
    let role_only = |ok: bool| {
        if ok {
            Allow
        } else {
            Deny(DenyReason::RoleNotAllowed)
        }
    };
    let wrong = Deny(DenyReason::WrongResource);

    match (action, resource) {
        (ViewHome(r), Resource::School(_)) => role_only(role == r),
        (ViewInbox, Resource::School(_)) => Allow,

        (a, Resource::School(_)) if a.is_admin() => {
            if !role.is_office() {
                Deny(DenyReason::RoleNotAllowed)
            } else {
                need(Permission::ManageRoles)
            }
        }

        (ViewFinanceHome, Resource::School(_)) => role_only(role == Role::FinanceOfficer),
        (ViewTuition, Resource::School(_)) => {
            if role.is_finance_capable() {
                need(Permission::Tuition)
            } else {
                Deny(DenyReason::RoleNotAllowed)
            }
        }
        (ViewReceipt, Resource::School(_)) => {
            if role.is_finance_capable() {
                need(Permission::Tuition)
            } else {
                Deny(DenyReason::RoleNotAllowed)
            }
        }
        (RecordTuition, Resource::School(_)) => {
            if role.is_finance_capable() {
                need(Permission::Tuition)
            } else {
                Deny(DenyReason::RoleNotAllowed)
            }
        }
        (AdjustCharges, Resource::School(_)) => {
            if role.is_finance_capable() {
                need(Permission::Tuition)
            } else {
                Deny(DenyReason::RoleNotAllowed)
            }
        }
        (ApproveAboveLimit, Resource::School(_)) => {
            if role == Role::Director {
                need(Permission::Tuition)
            } else {
                Deny(DenyReason::RoleNotAllowed)
            }
        }
        (ManageTuitionSettings, Resource::School(_)) => {
            if matches!(role, Role::Director | Role::FinanceOfficer) {
                need(Permission::Tuition)
            } else {
                Deny(DenyReason::RoleNotAllowed)
            }
        }
        (ViewSalary, Resource::School(_)) => {
            if role.is_finance_capable() {
                need(Permission::SalaryVisibility)
            } else {
                Deny(DenyReason::RoleNotAllowed)
            }
        }
        (ViewContacts, Resource::School(_)) => {
            if matches!(role, Role::Student | Role::Guardian) {
                Deny(DenyReason::RoleNotAllowed)
            } else {
                need(Permission::ContactVisibility)
            }
        }
        (AnnounceCover, Resource::School(_)) => {
            if role == Role::Teacher {
                need(Permission::CoverAnnouncements)
            } else {
                Deny(DenyReason::RoleNotAllowed)
            }
        }

        (ViewChild, Resource::Student { student_id, .. }) => match role {
            Role::Guardian => Decision::Defer(RelationshipCheck::GuardianCanViewChild {
                person_id: m.person_id,
                student_id: *student_id,
            }),
            _ => Deny(DenyReason::RoleNotAllowed),
        },
        (ViewChildCharges, Resource::Student { student_id, .. }) => match role {
            Role::Guardian => Decision::Defer(RelationshipCheck::GuardianCanSeeCharges {
                person_id: m.person_id,
                student_id: *student_id,
            }),
            _ => Deny(DenyReason::RoleNotAllowed),
        },
        (ViewOwnRecord, Resource::Student { student_id, .. }) => match role {
            Role::Student => Decision::Defer(RelationshipCheck::StudentOwnsRecord {
                person_id: m.person_id,
                student_id: *student_id,
            }),
            _ => Deny(DenyReason::RoleNotAllowed),
        },
        (ViewStudent, Resource::Student { student_id, .. }) => match role {
            Role::Director | Role::Administrator => Allow,
            Role::Teacher => Decision::Defer(RelationshipCheck::TeacherReachesStudent {
                person_id: m.person_id,
                student_id: *student_id,
            }),
            Role::Student => Decision::Defer(RelationshipCheck::StudentOwnsRecord {
                person_id: m.person_id,
                student_id: *student_id,
            }),
            // Guardians reach a child only through ViewChild; finance has no student records.
            Role::Guardian | Role::FinanceOfficer => Deny(DenyReason::RoleNotAllowed),
        },
        (ViewRoster, Resource::Group { group_id, .. }) => match role {
            Role::Director | Role::Administrator => Allow,
            Role::Teacher => Decision::Defer(RelationshipCheck::TeacherReachesGroup {
                person_id: m.person_id,
                group_id: *group_id,
            }),
            _ => Deny(DenyReason::RoleNotAllowed),
        },

        // Feature 002: student and family records (data-model.md "Access rules").
        (ListStudents, Resource::School(_)) => match role {
            Role::Director | Role::Administrator | Role::Teacher => Allow,
            Role::FinanceOfficer => need(Permission::Tuition),
            Role::Guardian | Role::Student => Deny(DenyReason::RoleNotAllowed),
        },
        (ViewStudentIdentity, Resource::Student { student_id, .. }) => match role {
            Role::Director | Role::Administrator => Allow,
            Role::FinanceOfficer => need(Permission::Tuition),
            Role::Teacher => teacher_reach(m, *student_id),
            Role::Guardian => guardian_view(m, *student_id),
            Role::Student => student_own(m, *student_id),
        },
        (ViewStudentBirthSex, Resource::Student { student_id, .. }) => match role {
            Role::Director | Role::Administrator => Allow,
            Role::FinanceOfficer | Role::Teacher => Deny(DenyReason::RoleNotAllowed),
            Role::Guardian => guardian_view(m, *student_id),
            Role::Student => student_own(m, *student_id),
        },
        (ViewGuardianNames, Resource::Student { student_id, .. }) => match role {
            Role::Director | Role::Administrator => Allow,
            Role::FinanceOfficer => need(Permission::Tuition),
            Role::Teacher => teacher_reach(m, *student_id),
            Role::Guardian => guardian_view(m, *student_id),
            Role::Student => Deny(DenyReason::RoleNotAllowed),
        },
        (ViewLinkFlags, Resource::Student { .. }) => match role {
            Role::Director | Role::Administrator => Allow,
            Role::FinanceOfficer => need(Permission::Tuition),
            Role::Teacher | Role::Guardian | Role::Student => Deny(DenyReason::RoleNotAllowed),
        },
        (ViewGuardianContact | CallGuardian, Resource::Student { student_id, .. }) => match role {
            Role::Director | Role::Administrator | Role::FinanceOfficer => {
                need(Permission::ContactVisibility)
            }
            // The grant is not enough for a teacher: the student must also be in reach.
            Role::Teacher if !m.has(Permission::ContactVisibility) => {
                Deny(DenyReason::MissingGrant(Permission::ContactVisibility))
            }
            Role::Teacher => teacher_reach(m, *student_id),
            Role::Guardian | Role::Student => Deny(DenyReason::RoleNotAllowed),
        },
        (
            WriteStudents | VerifyDeskIdentity | ImportStudents | ReviewDuplicates
            | SearchGuardians,
            Resource::School(_),
        ) => role_only(role.is_office()),
        // Someone who cannot see numbers must not type or confirm them.
        (ChangeContactNumber, Resource::School(_)) => {
            if role.is_office() {
                need(Permission::ContactVisibility)
            } else {
                Deny(DenyReason::RoleNotAllowed)
            }
        }

        // Feature 003: staff, groups and the weekly timetable (research R8).
        (ViewCalendar, Resource::School(_)) => role_only(role.is_office() || role == Role::Teacher),
        (
            ManageCalendar
            | ManageProgrammes
            | ManageRooms
            | ManageInventory
            | ManageCalendarExceptions
            | ManageTimetable
            | ViewDraftTimetable
            | PublishTimetable
            | ManageSessionChanges
            | PublishChanges
            | ViewStaffDirectory
            | ManageStaff
            | ViewGroups
            | ManageGroups
            | ManageEnrolments
            | ViewSchedule,
            Resource::School(_),
        ) => role_only(role.is_office()),
        (ViewOwnSchedule, Resource::School(_)) => role_only(role == Role::Teacher),
        (ViewStaffRecord, Resource::Staff { person_id, .. }) => match role {
            Role::Director | Role::Administrator => Allow,
            Role::Teacher | Role::FinanceOfficer if *person_id == m.person_id => Allow,
            _ => Deny(DenyReason::RoleNotAllowed),
        },
        (ViewStaffContact, Resource::Staff { person_id, .. }) => match role {
            Role::Student | Role::Guardian => Deny(DenyReason::RoleNotAllowed),
            // A staff member always sees their own number.
            _ if *person_id == m.person_id => Allow,
            Role::Director | Role::Administrator => need(Permission::ContactVisibility),
            Role::Teacher | Role::FinanceOfficer => Deny(DenyReason::RoleNotAllowed),
        },
        (ViewChildSchedule, Resource::Student { student_id, .. }) => match role {
            Role::Director | Role::Administrator => Allow,
            Role::Guardian => guardian_view(m, *student_id),
            Role::Student => student_own(m, *student_id),
            Role::Teacher => Decision::Defer(RelationshipCheck::TeacherReachesStudent {
                person_id: m.person_id,
                student_id: *student_id,
            }),
            Role::FinanceOfficer => Deny(DenyReason::RoleNotAllowed),
        },
        (ViewGroupSchedule, Resource::Group { group_id, .. }) => match role {
            Role::Director | Role::Administrator => Allow,
            Role::Teacher => Decision::Defer(RelationshipCheck::TeacherReachesGroup {
                person_id: m.person_id,
                group_id: *group_id,
            }),
            _ => Deny(DenyReason::RoleNotAllowed),
        },

        // Feature 004: teacher absence, cover and student attendance (research R7, R10).
        (OpenRoster, Resource::Session { session_id, .. }) => match role {
            Role::Director | Role::Administrator => Allow,
            Role::Teacher => Decision::Defer(RelationshipCheck::RegisterReader {
                membership_id: m.membership_id,
                session_id: *session_id,
            }),
            Role::Student | Role::Guardian | Role::FinanceOfficer => {
                Deny(DenyReason::RoleNotAllowed)
            }
        },
        (WriteRegister | CorrectMark, Resource::Session { session_id, .. }) => match role {
            Role::Director | Role::Administrator => Allow,
            // A teacher with a teaching assignment but not of record reads, never writes.
            Role::Teacher => Decision::Defer(RelationshipCheck::RegisterWriter {
                membership_id: m.membership_id,
                session_id: *session_id,
            }),
            Role::Student | Role::Guardian | Role::FinanceOfficer => {
                Deny(DenyReason::RoleNotAllowed)
            }
        },
        (ConvertToExcused, Resource::Session { session_id, .. }) => match role {
            // The director is always allowed (FR-025).
            Role::Director => Allow,
            Role::Administrator | Role::Teacher => {
                Decision::Defer(RelationshipCheck::ExcuseConversion {
                    membership_id: m.membership_id,
                    session_id: *session_id,
                    role,
                })
            }
            Role::Student | Role::Guardian | Role::FinanceOfficer => {
                Deny(DenyReason::RoleNotAllowed)
            }
        },
        (SubmitLate | ReleaseRegister | RemindTeacher, Resource::Session { .. }) => {
            role_only(role.is_office())
        }
        (ReportAbsence, Resource::School(_)) => {
            role_only(role.is_office() || role == Role::Teacher)
        }
        // The cover desk is the director, an administrator or the coordinator, who is a teacher-role
        // membership and gets the desk and nothing else.
        (ConfirmAbsence | CoverDesk | DecideCover, Resource::School(_)) => match role {
            Role::Director | Role::Administrator => Allow,
            Role::Teacher => Decision::Defer(RelationshipCheck::CoverCoordinator {
                membership_id: m.membership_id,
            }),
            Role::Student | Role::Guardian | Role::FinanceOfficer => {
                Deny(DenyReason::RoleNotAllowed)
            }
        },
        (AmendAbsence | ManageAttendanceSettings, Resource::School(_)) => {
            role_only(role.is_office())
        }
        (ViewChildAttendance, Resource::Student { student_id, .. }) => match role {
            Role::Director | Role::Administrator => Allow,
            // In the teacher's own context a pupil is in reach only through a teaching assignment or cover.
            Role::Teacher => teacher_reach(m, *student_id),
            Role::Guardian => guardian_view(m, *student_id),
            Role::Student => student_own(m, *student_id),
            Role::FinanceOfficer => Deny(DenyReason::RoleNotAllowed),
        },
        (StartContactAttempt, Resource::Student { .. }) => match role {
            Role::Director | Role::Administrator => need(Permission::ContactVisibility),
            Role::Teacher | Role::Student | Role::Guardian | Role::FinanceOfficer => {
                Deny(DenyReason::RoleNotAllowed)
            }
        },

        // Feature 029: learning records.
        (ViewProgress, Resource::Student { student_id, .. }) => match role {
            Role::Director | Role::Administrator => Allow,
            Role::Teacher => teaches(m, *student_id),
            Role::Guardian => guardian_view(m, *student_id),
            Role::Student => student_own(m, *student_id),
            Role::FinanceOfficer => Deny(DenyReason::RoleNotAllowed),
        },
        (ViewProgress, Resource::Group { group_id, .. }) => match role {
            Role::Director | Role::Administrator => Allow,
            Role::Teacher => Decision::Defer(RelationshipCheck::TeacherTeachesGroup {
                person_id: m.person_id,
                group_id: *group_id,
            }),
            Role::Guardian | Role::Student | Role::FinanceOfficer => {
                Deny(DenyReason::RoleNotAllowed)
            }
        },
        (ManageProgressSettings, Resource::School(_)) => role_only(role.is_office()),
        (RecordProgress, Resource::Student { student_id, .. }) => match role {
            Role::Teacher => teaches(m, *student_id),
            _ => Deny(DenyReason::RoleNotAllowed),
        },

        (RecordProgress, Resource::Group { group_id, .. }) => match role {
            Role::Teacher => Decision::Defer(RelationshipCheck::TeacherTeachesGroup {
                person_id: m.person_id,
                group_id: *group_id,
            }),
            _ => Deny(DenyReason::RoleNotAllowed),
        },

        (SetLearningUnit | SetProgressGoals, Resource::Student { student_id, .. }) => match role {
            Role::Director | Role::Administrator => Allow,
            Role::Teacher => teaches(m, *student_id),
            Role::Guardian | Role::Student | Role::FinanceOfficer => {
                Deny(DenyReason::RoleNotAllowed)
            }
        },

        // Console actions and mismatched resource kinds.
        _ => wrong,
    }
}

fn teacher_reach(m: &Member, student_id: Uuid) -> Decision {
    Decision::Defer(RelationshipCheck::TeacherReachesStudent {
        person_id: m.person_id,
        student_id,
    })
}

fn teaches(m: &Member, student_id: Uuid) -> Decision {
    Decision::Defer(RelationshipCheck::TeacherTeachesStudent {
        person_id: m.person_id,
        student_id,
    })
}

fn guardian_view(m: &Member, student_id: Uuid) -> Decision {
    Decision::Defer(RelationshipCheck::GuardianCanViewChild {
        person_id: m.person_id,
        student_id,
    })
}

fn student_own(m: &Member, student_id: Uuid) -> Decision {
    Decision::Defer(RelationshipCheck::StudentOwnsRecord {
        person_id: m.person_id,
        student_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    fn block_on<F: Future>(f: F) -> F::Output {
        let mut f = pin!(f);
        let mut cx = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
                return v;
            }
        }
    }

    const SCHOOL_A: Uuid = Uuid::from_u128(0xa);
    const SCHOOL_B: Uuid = Uuid::from_u128(0xb);
    const PERSON: Uuid = Uuid::from_u128(1);
    const CHILD: Uuid = Uuid::from_u128(100);
    const GROUP: Uuid = Uuid::from_u128(200);

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()
    }

    fn member(role: Role, grants: &[Permission]) -> Actor {
        Actor::Member(Member {
            school_id: SCHOOL_A,
            membership_id: Uuid::from_u128(7),
            person_id: PERSON,
            role,
            grants: grants.to_vec(),
        })
    }

    fn with_defaults(role: Role) -> Actor {
        member(role, crate::roles::default_permissions(role))
    }

    fn school() -> Resource {
        Resource::School(SCHOOL_A)
    }

    fn allowed(a: &Actor, act: Action, r: Resource) -> bool {
        block_on(can_with(a, act, &r, &DenyAll, today())).is_allowed()
    }

    const ADMIN_ACTIONS: [Action; 10] = [
        Action::ViewPeople,
        Action::ManagePeople,
        Action::ManageInvitations,
        Action::ManageSettings,
        Action::ManageCampuses,
        Action::ManageMemberships,
        Action::EndSessions,
        Action::ManageGrants,
        Action::ViewAudit,
        Action::ManageSupportGrants,
    ];

    /// 029 FR-020 to FR-022: who reads and who records a pupil's learning, role by role.
    #[test]
    fn progress_is_recorded_by_assigned_teachers_only() {
        struct Facts {
            teaches: bool,
            linked: bool,
            own: bool,
        }
        impl RelationshipProvider for Facts {
            async fn teacher_teaches_student(&self, _: Uuid, _: Uuid, _: NaiveDate) -> bool {
                self.teaches
            }
            // A cover teacher reaches the pupil in general and still gets nothing.
            async fn teacher_reaches_student(&self, _: Uuid, _: Uuid, _: NaiveDate) -> bool {
                true
            }
            async fn guardian_can_view_child(&self, _: Uuid, _: Uuid, _: NaiveDate) -> bool {
                self.linked
            }
            async fn student_owns_record(&self, _: Uuid, _: Uuid) -> bool {
                self.own
            }
        }
        let child = Resource::Student {
            school_id: SCHOOL_A,
            student_id: CHILD,
        };
        let check = |role, act, facts: &Facts| {
            block_on(can_with(
                &member(role, &Permission::ALL),
                act,
                &child,
                facts,
                today(),
            ))
            .is_allowed()
        };
        let all = Facts {
            teaches: true,
            linked: true,
            own: true,
        };
        let none = Facts {
            teaches: false,
            linked: false,
            own: false,
        };
        for role in Role::ALL {
            let office = matches!(role, Role::Director | Role::Administrator);
            assert_eq!(
                check(role, Action::ViewProgress, &all),
                role != Role::FinanceOfficer,
                "{role:?}"
            );
            assert_eq!(
                check(role, Action::RecordProgress, &all),
                role == Role::Teacher,
                "{role:?}"
            );
            assert_eq!(check(role, Action::ViewProgress, &none), office, "{role:?}");
            assert!(!check(role, Action::RecordProgress, &none), "{role:?}");
            assert_eq!(
                check(role, Action::SetLearningUnit, &all),
                office || role == Role::Teacher,
                "{role:?}"
            );
            assert_eq!(
                check(role, Action::SetLearningUnit, &none),
                office,
                "{role:?}"
            );
            assert_eq!(
                check(role, Action::SetProgressGoals, &none),
                office,
                "{role:?}"
            );
            let on = |resource: &Resource, act| {
                block_on(can_with(
                    &member(role, &Permission::ALL),
                    act,
                    resource,
                    &none,
                    today(),
                ))
                .is_allowed()
            };
            assert_eq!(
                on(&Resource::School(SCHOOL_A), Action::ManageProgressSettings),
                office,
                "{role:?}"
            );
            // A group's roster: the office, or a teaching assignment; nothing else reaches it.
            let group = Resource::Group {
                school_id: SCHOOL_A,
                group_id: GROUP,
            };
            assert_eq!(on(&group, Action::ViewProgress), office, "{role:?}");
            assert!(!on(&group, Action::RecordProgress), "{role:?}");
        }
        let elsewhere = Resource::Student {
            school_id: SCHOOL_B,
            student_id: CHILD,
        };
        assert!(
            !block_on(can_with(
                &with_defaults(Role::Director),
                Action::ViewProgress,
                &elsewhere,
                &all,
                today()
            ))
            .is_allowed()
        );
    }

    #[test]
    fn each_role_reaches_only_its_own_home() {
        for r in Role::ALL {
            let a = with_defaults(r);
            for other in Role::ALL {
                assert_eq!(
                    allowed(&a, Action::ViewHome(other), school()),
                    r == other,
                    "{r:?} -> {other:?}"
                );
            }
        }
    }

    #[test]
    fn director_administers_by_default() {
        let a = with_defaults(Role::Director);
        for act in ADMIN_ACTIONS {
            assert!(allowed(&a, act, school()), "{act:?}");
        }
    }

    #[test]
    fn administrator_needs_manage_roles_to_administer() {
        let plain = with_defaults(Role::Administrator);
        let delegated = member(Role::Administrator, &[Permission::ManageRoles]);
        for act in ADMIN_ACTIONS {
            assert_eq!(
                can(&plain, act, &school()),
                Decision::Deny(DenyReason::MissingGrant(Permission::ManageRoles))
            );
            assert!(allowed(&delegated, act, school()));
        }
    }

    #[test]
    fn teacher_never_reaches_finance_or_settings_even_with_grants() {
        let teacher = member(Role::Teacher, &Permission::ALL);
        for act in ADMIN_ACTIONS {
            assert!(!allowed(&teacher, act, school()), "{act:?}");
        }
        for act in [
            Action::ViewFinanceHome,
            Action::ViewTuition,
            Action::ViewSalary,
        ] {
            assert!(!allowed(&teacher, act, school()), "{act:?}");
        }
        assert!(!allowed(
            &with_defaults(Role::Teacher),
            Action::ManageSettings,
            school()
        ));
    }

    #[test]
    fn students_and_guardians_have_no_admin_or_finance_even_with_grants() {
        for r in [Role::Student, Role::Guardian] {
            let a = member(r, &Permission::ALL);
            for act in ADMIN_ACTIONS {
                assert!(!allowed(&a, act, school()));
            }
            for act in [
                Action::ViewTuition,
                Action::ViewSalary,
                Action::ViewContacts,
                Action::ViewFinanceHome,
            ] {
                assert!(!allowed(&a, act, school()), "{r:?} {act:?}");
            }
        }
    }

    #[test]
    fn salary_never_by_default_even_for_directors() {
        let director = with_defaults(Role::Director);
        assert_eq!(
            can(&director, Action::ViewSalary, &school()),
            Decision::Deny(DenyReason::MissingGrant(Permission::SalaryVisibility))
        );
        for r in Role::ALL {
            assert!(
                !allowed(&with_defaults(r), Action::ViewSalary, school()),
                "{r:?}"
            );
        }
        let granted = member(Role::Director, &[Permission::SalaryVisibility]);
        assert!(allowed(&granted, Action::ViewSalary, school()));
    }

    #[test]
    fn tuition_without_salary_for_administrator() {
        let a = member(Role::Administrator, &[Permission::Tuition]);
        assert!(allowed(&a, Action::ViewTuition, school()));
        assert!(!allowed(&a, Action::ViewSalary, school()));
        assert!(!allowed(&a, Action::ViewContacts, school()));
    }

    #[test]
    fn finance_officer_needs_each_grant() {
        let plain = with_defaults(Role::FinanceOfficer);
        assert!(allowed(&plain, Action::ViewFinanceHome, school()));
        assert!(!allowed(&plain, Action::ViewTuition, school()));
        assert!(!allowed(&plain, Action::ViewSalary, school()));
        assert!(!allowed(&plain, Action::ManageSettings, school()));
        let granted = member(
            Role::FinanceOfficer,
            &[Permission::Tuition, Permission::SalaryVisibility],
        );
        assert!(allowed(&granted, Action::ViewTuition, school()));
        assert!(allowed(&granted, Action::ViewSalary, school()));
    }

    #[test]
    fn contact_numbers_and_cover_announcements_need_grants() {
        assert!(!allowed(
            &with_defaults(Role::Administrator),
            Action::ViewContacts,
            school()
        ));
        assert!(!allowed(
            &with_defaults(Role::Teacher),
            Action::ViewContacts,
            school()
        ));
        assert!(allowed(
            &with_defaults(Role::Director),
            Action::ViewContacts,
            school()
        ));
        assert!(allowed(
            &member(Role::Teacher, &[Permission::ContactVisibility]),
            Action::ViewContacts,
            school()
        ));
        assert!(!allowed(
            &with_defaults(Role::Teacher),
            Action::AnnounceCover,
            school()
        ));
        assert!(allowed(
            &member(Role::Teacher, &[Permission::CoverAnnouncements]),
            Action::AnnounceCover,
            school()
        ));
    }

    #[test]
    fn other_school_is_denied_for_every_action() {
        let a = with_defaults(Role::Director);
        let other = Resource::School(SCHOOL_B);
        for act in ADMIN_ACTIONS {
            assert_eq!(
                can(&a, act, &other),
                Decision::Deny(DenyReason::OtherSchool)
            );
        }
        assert_eq!(
            can(&a, Action::ViewHome(Role::Director), &other),
            Decision::Deny(DenyReason::OtherSchool)
        );
        let student = Resource::Student {
            school_id: SCHOOL_B,
            student_id: CHILD,
        };
        assert_eq!(
            can(&a, Action::ViewStudent, &student),
            Decision::Deny(DenyReason::OtherSchool)
        );
    }

    #[test]
    fn operator_reaches_nothing_without_support_grant() {
        let op = Actor::Operator(Operator {
            support_grant_school: None,
        });
        for act in ADMIN_ACTIONS {
            assert_eq!(
                can(&op, act, &school()),
                Decision::Deny(DenyReason::NoSupportGrant)
            );
        }
        for r in Role::ALL {
            assert!(!allowed(&op, Action::ViewHome(r), school()));
        }
        let student = Resource::Student {
            school_id: SCHOOL_A,
            student_id: CHILD,
        };
        assert!(!allowed(&op, Action::ViewStudent, student));
        let group = Resource::Group {
            school_id: SCHOOL_A,
            group_id: GROUP,
        };
        assert!(!allowed(&op, Action::ViewRoster, group));
        // Console and school metadata only.
        assert!(allowed(&op, Action::ViewOpsConsole, Resource::Platform));
        assert!(allowed(&op, Action::ViewSchoolMetadata, school()));
    }

    #[test]
    fn operator_with_support_grant_reads_only_that_school() {
        let op = Actor::Operator(Operator {
            support_grant_school: Some(SCHOOL_A),
        });
        let student = Resource::Student {
            school_id: SCHOOL_A,
            student_id: CHILD,
        };
        assert!(allowed(&op, Action::ViewStudent, student));
        assert!(allowed(&op, Action::ViewPeople, school()));
        // Never writes, grants, salary, tuition or phone numbers.
        for act in [
            Action::ManageSettings,
            Action::ManageGrants,
            Action::ManageSupportGrants,
            Action::ManageMemberships,
            Action::ViewSalary,
            Action::ViewTuition,
            Action::ViewContacts,
        ] {
            assert!(!allowed(&op, act, school()), "{act:?}");
        }
        // Another school stays closed.
        assert!(!allowed(
            &op,
            Action::ViewPeople,
            Resource::School(SCHOOL_B)
        ));
    }

    fn cover_grant() -> GrantRequest {
        GrantRequest {
            permission: Permission::CoverAnnouncements,
            scoped_to_group: true,
            has_end: true,
        }
    }

    #[test]
    fn every_grant_needs_manage_roles_except_the_cover_desk_exception() {
        let director = with_defaults(Role::Director);
        let delegated = member(Role::Administrator, &[Permission::ManageRoles]);
        let plain_admin = with_defaults(Role::Administrator);
        let teacher = with_defaults(Role::Teacher);
        for p in Permission::ALL {
            let request = GrantRequest {
                permission: p,
                scoped_to_group: false,
                has_end: false,
            };
            assert_eq!(
                grant_route(&director, &request, false),
                Ok(GrantRoute::ManageRoles),
                "{p:?}"
            );
            assert_eq!(
                grant_route(&delegated, &request, false),
                Ok(GrantRoute::ManageRoles),
                "{p:?}"
            );
            assert_eq!(
                grant_route(&plain_admin, &request, false),
                Err(DenyReason::MissingGrant(Permission::ManageRoles)),
                "{p:?}"
            );
            assert_eq!(
                grant_route(&teacher, &request, false),
                Err(DenyReason::RoleNotAllowed),
                "{p:?}"
            );
            // A cover coordinator is not a manager: no unscoped cover grant, no other permission.
            assert_eq!(
                grant_route(&teacher, &request, true),
                Err(DenyReason::RoleNotAllowed),
                "{p:?}"
            );
        }
    }

    #[test]
    fn the_cover_desk_may_grant_a_scoped_cover_announcement_with_an_end_and_nothing_else() {
        let plain_admin = with_defaults(Role::Administrator);
        let teacher = with_defaults(Role::Teacher);
        let guardian = with_defaults(Role::Guardian);
        // The director and an administrator are the cover desk; a teacher only as the coordinator.
        assert_eq!(
            grant_route(&plain_admin, &cover_grant(), false),
            Ok(GrantRoute::CoverDesk)
        );
        assert_eq!(
            grant_route(&teacher, &cover_grant(), true),
            Ok(GrantRoute::CoverDesk)
        );
        assert_eq!(
            grant_route(&teacher, &cover_grant(), false),
            Err(DenyReason::RoleNotAllowed)
        );
        assert_eq!(
            grant_route(&guardian, &cover_grant(), false),
            Err(DenyReason::RoleNotAllowed)
        );
        // The exception is exactly this shape: another permission, no group or no end is not it.
        for request in [
            GrantRequest {
                permission: Permission::ContactVisibility,
                ..cover_grant()
            },
            GrantRequest {
                permission: Permission::Tuition,
                ..cover_grant()
            },
            GrantRequest {
                scoped_to_group: false,
                ..cover_grant()
            },
            GrantRequest {
                has_end: false,
                ..cover_grant()
            },
        ] {
            assert_eq!(
                grant_route(&plain_admin, &request, false),
                Err(DenyReason::MissingGrant(Permission::ManageRoles)),
                "{request:?}"
            );
            assert_eq!(
                grant_route(&teacher, &request, true),
                Err(DenyReason::RoleNotAllowed),
                "{request:?}"
            );
        }
        // A manager takes the ordinary route even for a cover grant.
        assert_eq!(
            grant_route(&with_defaults(Role::Director), &cover_grant(), false),
            Ok(GrantRoute::ManageRoles)
        );
    }

    #[test]
    fn an_operator_never_creates_a_grant() {
        let op = Actor::Operator(Operator {
            support_grant_school: Some(SCHOOL_A),
        });
        assert_eq!(
            grant_route(&op, &cover_grant(), true),
            Err(DenyReason::WrongResource)
        );
    }

    #[test]
    fn each_sensitive_permission_opens_only_its_own_area() {
        // FR-017: separate permissions. A holder of one never reaches the area of another.
        let areas = [Action::ViewTuition, Action::ViewSalary];
        for role in [Role::Director, Role::Administrator, Role::FinanceOfficer] {
            for (grant, opens) in [
                (Permission::Tuition, [true, false]),
                (Permission::SalaryVisibility, [false, true]),
                (Permission::ManageRoles, [false, false]),
                (Permission::ContactVisibility, [false, false]),
            ] {
                let a = member(role, &[grant]);
                assert_eq!(
                    areas.map(|act| allowed(&a, act, school())),
                    opens,
                    "{role:?} {grant:?}"
                );
            }
        }
    }

    #[test]
    fn tuition_writes_follow_the_role_and_the_tuition_grant() {
        // 006 research R8: [RecordTuition, AdjustCharges, ApproveAboveLimit, ManageTuitionSettings].
        let acts = [
            Action::RecordTuition,
            Action::AdjustCharges,
            Action::ApproveAboveLimit,
            Action::ManageTuitionSettings,
        ];
        for (role, with_grant) in [
            (Role::Director, [true, true, true, true]),
            (Role::Administrator, [true, true, false, false]),
            (Role::FinanceOfficer, [true, true, false, true]),
            (Role::Teacher, [false; 4]),
            (Role::Guardian, [false; 4]),
            (Role::Student, [false; 4]),
        ] {
            assert_eq!(
                acts.map(|act| allowed(&member(role, &[Permission::Tuition]), act, school())),
                with_grant,
                "{role:?}"
            );
            let others = [
                Permission::ManageRoles,
                Permission::SalaryVisibility,
                Permission::ContactVisibility,
            ];
            assert_eq!(
                acts.map(|act| allowed(&member(role, &others), act, school())),
                [false; 4],
                "{role:?} without tuition"
            );
        }
    }

    #[test]
    fn a_receipt_is_for_finance_with_the_grant_and_never_for_a_child_charges_viewer() {
        for (role, expected) in [
            (Role::Director, true),
            (Role::Administrator, true),
            (Role::FinanceOfficer, true),
            (Role::Teacher, false),
            (Role::Guardian, false),
            (Role::Student, false),
        ] {
            assert_eq!(
                allowed(
                    &member(role, &[Permission::Tuition]),
                    Action::ViewReceipt,
                    school()
                ),
                expected,
                "{role:?}"
            );
            assert!(
                !allowed(
                    &member(role, &[Permission::ManageRoles]),
                    Action::ViewReceipt,
                    school()
                ),
                "{role:?} without tuition"
            );
        }
        // Seeing a child's charges opens no receipt: the guardian is denied outright, the payer reads
        // theirs through row-level security.
        let guardian = with_defaults(Role::Guardian);
        let child = Resource::Student {
            school_id: SCHOOL_A,
            student_id: CHILD,
        };
        assert!(!allowed(&guardian, Action::ViewReceipt, child));
    }

    #[test]
    fn members_cannot_use_the_operator_console() {
        let a = with_defaults(Role::Director);
        assert!(!allowed(&a, Action::ViewOpsConsole, Resource::Platform));
    }

    #[test]
    fn relationships_deny_by_default() {
        let student = Resource::Student {
            school_id: SCHOOL_A,
            student_id: CHILD,
        };
        let group = Resource::Group {
            school_id: SCHOOL_A,
            group_id: GROUP,
        };
        let guardian = with_defaults(Role::Guardian);
        let teacher = with_defaults(Role::Teacher);
        let pupil = with_defaults(Role::Student);
        assert!(matches!(
            can(&guardian, Action::ViewChild, &student),
            Decision::Defer(_)
        ));
        assert!(!allowed(&guardian, Action::ViewChild, student));
        assert!(!allowed(&guardian, Action::ViewChildCharges, student));
        assert!(!allowed(&pupil, Action::ViewOwnRecord, student));
        assert!(!allowed(&teacher, Action::ViewRoster, group));
        assert!(!allowed(&teacher, Action::ViewStudent, student));
    }

    struct Linked;
    impl RelationshipProvider for Linked {
        async fn guardian_can_view_child(&self, p: Uuid, s: Uuid, _on: NaiveDate) -> bool {
            p == PERSON && s == CHILD
        }
        async fn student_owns_record(&self, p: Uuid, s: Uuid) -> bool {
            p == PERSON && s == CHILD
        }
        async fn teacher_reaches_group(&self, p: Uuid, g: Uuid, _on: NaiveDate) -> bool {
            p == PERSON && g == GROUP
        }
    }

    #[test]
    fn verified_relationships_allow_exactly_that_link() {
        let child = Resource::Student {
            school_id: SCHOOL_A,
            student_id: CHILD,
        };
        let sibling = Resource::Student {
            school_id: SCHOOL_A,
            student_id: Uuid::from_u128(101),
        };
        let guardian = with_defaults(Role::Guardian);
        assert!(
            block_on(can_with(
                &guardian,
                Action::ViewChild,
                &child,
                &Linked,
                today()
            ))
            .is_allowed()
        );
        assert_eq!(
            block_on(can_with(
                &guardian,
                Action::ViewChild,
                &sibling,
                &Linked,
                today()
            )),
            Decision::Deny(DenyReason::NoRelationship)
        );
        // Seeing the child does not imply seeing charges.
        assert!(
            !block_on(can_with(
                &guardian,
                Action::ViewChildCharges,
                &child,
                &Linked,
                today()
            ))
            .is_allowed()
        );
        // The teacher-who-is-a-parent: the guardian link grants nothing in the teacher context.
        let teacher = with_defaults(Role::Teacher);
        assert!(
            !block_on(can_with(
                &teacher,
                Action::ViewChild,
                &child,
                &Linked,
                today()
            ))
            .is_allowed()
        );
        assert!(
            !block_on(can_with(
                &teacher,
                Action::ViewStudent,
                &child,
                &Linked,
                today()
            ))
            .is_allowed()
        );
        let group = Resource::Group {
            school_id: SCHOOL_A,
            group_id: GROUP,
        };
        assert!(
            block_on(can_with(
                &teacher,
                Action::ViewRoster,
                &group,
                &Linked,
                today()
            ))
            .is_allowed()
        );
        // A guardian cannot use ViewStudent or ViewRoster.
        assert!(
            !block_on(can_with(
                &guardian,
                Action::ViewStudent,
                &child,
                &Linked,
                today()
            ))
            .is_allowed()
        );
        assert!(
            !block_on(can_with(
                &guardian,
                Action::ViewRoster,
                &group,
                &Linked,
                today()
            ))
            .is_allowed()
        );
        let pupil = with_defaults(Role::Student);
        assert!(
            block_on(can_with(
                &pupil,
                Action::ViewOwnRecord,
                &child,
                &Linked,
                today()
            ))
            .is_allowed()
        );
    }

    #[test]
    fn office_reaches_students_and_groups_without_provider() {
        let student = Resource::Student {
            school_id: SCHOOL_A,
            student_id: CHILD,
        };
        let group = Resource::Group {
            school_id: SCHOOL_A,
            group_id: GROUP,
        };
        for r in [Role::Director, Role::Administrator] {
            let a = with_defaults(r);
            assert!(allowed(&a, Action::ViewStudent, student));
            assert!(allowed(&a, Action::ViewRoster, group));
        }
        let fin = with_defaults(Role::FinanceOfficer);
        assert!(!allowed(&fin, Action::ViewStudent, student));
        assert!(!allowed(&fin, Action::ViewRoster, group));
    }

    #[test]
    fn mismatched_resource_is_denied() {
        let a = with_defaults(Role::Director);
        assert_eq!(
            can(&a, Action::ViewStudent, &school()),
            Decision::Deny(DenyReason::WrongResource)
        );
        assert_eq!(
            can(&a, Action::ManageSettings, &Resource::Platform),
            Decision::Deny(DenyReason::WrongResource)
        );
    }

    // -----------------------------------------------------------------------------------------
    // Feature 002: the matrix of data-model.md "Access rules", one table, every row and role.
    // -----------------------------------------------------------------------------------------

    /// What a cell of the matrix says for one role.
    #[derive(Clone, Copy, Debug)]
    enum Cell {
        /// Allowed by the role alone.
        Yes,
        /// Never, whatever the grants.
        No,
        /// Allowed once the role holds the permission.
        Grant(Permission),
        /// Allowed once the relationship holds (the check named).
        Link(Rel),
        /// Needs the permission first, then the relationship.
        GrantThenLink(Permission, Rel),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Rel {
        TeacherReach,
        GuardianLink,
        OwnRecord,
    }

    fn rel_of(check: RelationshipCheck) -> Rel {
        match check {
            RelationshipCheck::TeacherReachesStudent { .. } => Rel::TeacherReach,
            RelationshipCheck::GuardianCanViewChild { .. } => Rel::GuardianLink,
            RelationshipCheck::StudentOwnsRecord { .. } => Rel::OwnRecord,
            other => panic!("unexpected check {other:?}"),
        }
    }

    use Cell::{Grant, GrantThenLink, Link, No, Yes};

    const TEACHER: Cell = Link(Rel::TeacherReach);
    const GUARDIAN: Cell = Link(Rel::GuardianLink);
    const OWN: Cell = Link(Rel::OwnRecord);
    const TUITION: Cell = Grant(Permission::Tuition);
    const CONTACT: Cell = Grant(Permission::ContactVisibility);
    const TEACHER_CONTACT: Cell = GrantThenLink(Permission::ContactVisibility, Rel::TeacherReach);

    /// Columns: director, administrator, finance officer, teacher, guardian, student.
    fn matrix() -> Vec<(Action, Resource, [Cell; 6])> {
        let school = Resource::School(SCHOOL_A);
        let student = Resource::Student {
            school_id: SCHOOL_A,
            student_id: CHILD,
        };
        vec![
            // Search and list students: all / all / with tuition: all / in reach (the query) / the
            // family app / own. The directory itself is closed to guardians and students.
            (
                Action::ListStudents,
                school,
                [Yes, Yes, TUITION, Yes, No, No],
            ),
            // Student fields: name, school number, status.
            (
                Action::ViewStudentIdentity,
                student,
                [Yes, Yes, TUITION, TEACHER, GUARDIAN, OWN],
            ),
            // Student fields: date of birth, sex.
            (
                Action::ViewStudentBirthSex,
                student,
                [Yes, Yes, No, No, GUARDIAN, OWN],
            ),
            // Guardian name, relationship, priority.
            (
                Action::ViewGuardianNames,
                student,
                [Yes, Yes, TUITION, TEACHER, GUARDIAN, No],
            ),
            // Link flags.
            (
                Action::ViewLinkFlags,
                student,
                [Yes, Yes, TUITION, No, No, No],
            ),
            // A student's week (feature 019).
            (
                Action::ViewChildSchedule,
                student,
                [Yes, Yes, No, TEACHER, GUARDIAN, OWN],
            ),
            // Guardian number, email, verified state; and calling.
            (
                Action::ViewGuardianContact,
                student,
                [CONTACT, CONTACT, CONTACT, TEACHER_CONTACT, No, No],
            ),
            (
                Action::CallGuardian,
                student,
                [CONTACT, CONTACT, CONTACT, TEACHER_CONTACT, No, No],
            ),
            // Enrol, edit, change status, links.
            (Action::WriteStudents, school, [Yes, Yes, No, No, No, No]),
            // Enter or change a number; stamp it as verified.
            (
                Action::ChangeContactNumber,
                school,
                [CONTACT, CONTACT, No, No, No, No],
            ),
            // Verify identity, relationship and payer role.
            (
                Action::VerifyDeskIdentity,
                school,
                [Yes, Yes, No, No, No, No],
            ),
            // Import; review and resolve duplicates; search guardians.
            (Action::ImportStudents, school, [Yes, Yes, No, No, No, No]),
            (Action::ReviewDuplicates, school, [Yes, Yes, No, No, No, No]),
            (Action::SearchGuardians, school, [Yes, Yes, No, No, No, No]),
        ]
    }

    const ROLES: [Role; 6] = [
        Role::Director,
        Role::Administrator,
        Role::FinanceOfficer,
        Role::Teacher,
        Role::Guardian,
        Role::Student,
    ];

    #[test]
    fn the_student_matrix_holds_for_every_row_and_role() {
        for (action, resource, cells) in matrix() {
            for (role, cell) in ROLES.into_iter().zip(cells) {
                // A member with no grant, and one who holds every permission: a role-only denial
                // must survive the second.
                let bare = can(&member(role, &[]), action, &resource);
                let full = can(&member(role, &Permission::ALL), action, &resource);
                let what = format!("{action:?} for {role:?} ({cell:?})");
                match cell {
                    Cell::Yes => {
                        assert_eq!(bare, Decision::Allow, "{what}");
                        assert_eq!(full, Decision::Allow, "{what}");
                    }
                    Cell::No => {
                        assert_eq!(bare, Decision::Deny(DenyReason::RoleNotAllowed), "{what}");
                        assert_eq!(
                            full,
                            Decision::Deny(DenyReason::RoleNotAllowed),
                            "{what}: with every grant"
                        );
                    }
                    Cell::Grant(p) => {
                        assert_eq!(bare, Decision::Deny(DenyReason::MissingGrant(p)), "{what}");
                        assert_eq!(full, Decision::Allow, "{what}");
                    }
                    Cell::Link(rel) => {
                        let Decision::Defer(check) = bare else {
                            panic!("{what}: {bare:?}")
                        };
                        assert_eq!(rel_of(check), rel, "{what}");
                        let Decision::Defer(check) = full else {
                            panic!("{what}: {full:?}")
                        };
                        assert_eq!(rel_of(check), rel, "{what}");
                    }
                    Cell::GrantThenLink(p, rel) => {
                        assert_eq!(bare, Decision::Deny(DenyReason::MissingGrant(p)), "{what}");
                        let Decision::Defer(check) = full else {
                            panic!("{what}: {full:?}")
                        };
                        assert_eq!(rel_of(check), rel, "{what}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_matrix_has_a_row_for_every_student_action() {
        let in_matrix: Vec<Action> = matrix().into_iter().map(|(a, _, _)| a).collect();
        for action in [
            Action::ListStudents,
            Action::ViewStudentIdentity,
            Action::ViewStudentBirthSex,
            Action::ViewGuardianNames,
            Action::ViewLinkFlags,
            Action::ViewGuardianContact,
            Action::CallGuardian,
            Action::WriteStudents,
            Action::ChangeContactNumber,
            Action::VerifyDeskIdentity,
            Action::ImportStudents,
            Action::ReviewDuplicates,
            Action::SearchGuardians,
        ] {
            assert!(
                in_matrix.contains(&action),
                "{action:?} has no row in the matrix"
            );
        }
    }

    /// Reach for exactly one student of the school, the same one for every relationship.
    struct Reach;

    impl RelationshipProvider for Reach {
        async fn teacher_reaches_student(&self, p: Uuid, s: Uuid, _on: NaiveDate) -> bool {
            p == PERSON && s == CHILD
        }
        async fn guardian_can_view_child(&self, p: Uuid, s: Uuid, _on: NaiveDate) -> bool {
            p == PERSON && s == CHILD
        }
        async fn student_owns_record(&self, p: Uuid, s: Uuid) -> bool {
            p == PERSON && s == CHILD
        }
    }

    #[test]
    fn a_relationship_row_allows_exactly_the_related_student() {
        let linked = Resource::Student {
            school_id: SCHOOL_A,
            student_id: CHILD,
        };
        let unrelated = Resource::Student {
            school_id: SCHOOL_A,
            student_id: Uuid::from_u128(101),
        };
        let decide = |role: Role, grants: &[Permission], action: Action, r: &Resource| {
            block_on(can_with(&member(role, grants), action, r, &Reach, today()))
        };
        let contact = [Permission::ContactVisibility];
        // A teacher with contact_visibility and reach sees the contact; without reach, nothing.
        assert!(
            decide(
                Role::Teacher,
                &contact,
                Action::ViewGuardianContact,
                &linked
            )
            .is_allowed()
        );
        assert!(decide(Role::Teacher, &contact, Action::CallGuardian, &linked).is_allowed());
        assert_eq!(
            decide(
                Role::Teacher,
                &contact,
                Action::ViewGuardianContact,
                &unrelated
            ),
            Decision::Deny(DenyReason::NoRelationship)
        );
        // Reach without the grant shows names but no contact.
        assert!(decide(Role::Teacher, &[], Action::ViewGuardianNames, &linked).is_allowed());
        assert_eq!(
            decide(Role::Teacher, &[], Action::ViewGuardianContact, &linked),
            Decision::Deny(DenyReason::MissingGrant(Permission::ContactVisibility))
        );
        // A teacher never sees date of birth or sex, even in reach.
        assert!(
            !decide(
                Role::Teacher,
                &Permission::ALL,
                Action::ViewStudentBirthSex,
                &linked
            )
            .is_allowed()
        );
        // A guardian: the linked child only, and never the contact or the flags.
        assert!(decide(Role::Guardian, &[], Action::ViewStudentBirthSex, &linked).is_allowed());
        assert_eq!(
            decide(Role::Guardian, &[], Action::ViewStudentIdentity, &unrelated),
            Decision::Deny(DenyReason::NoRelationship)
        );
        assert!(
            !decide(
                Role::Guardian,
                &Permission::ALL,
                Action::ViewGuardianContact,
                &linked
            )
            .is_allowed()
        );
        assert!(
            !decide(
                Role::Guardian,
                &Permission::ALL,
                Action::ViewLinkFlags,
                &linked
            )
            .is_allowed()
        );
        // A student: their own record only, and no guardian names.
        assert!(decide(Role::Student, &[], Action::ViewStudentIdentity, &linked).is_allowed());
        assert_eq!(
            decide(Role::Student, &[], Action::ViewStudentIdentity, &unrelated),
            Decision::Deny(DenyReason::NoRelationship)
        );
        assert!(!decide(Role::Student, &[], Action::ViewGuardianNames, &linked).is_allowed());
        // The finance officer needs tuition for the identity and the payer flags, never for birth or sex.
        assert!(
            decide(
                Role::FinanceOfficer,
                &[Permission::Tuition],
                Action::ViewLinkFlags,
                &linked
            )
            .is_allowed()
        );
        assert!(
            !decide(
                Role::FinanceOfficer,
                &[],
                Action::ViewStudentIdentity,
                &linked
            )
            .is_allowed()
        );
        assert!(
            !decide(
                Role::FinanceOfficer,
                &Permission::ALL,
                Action::ViewStudentBirthSex,
                &linked
            )
            .is_allowed()
        );
    }

    #[test]
    fn the_student_actions_are_closed_to_other_schools_and_to_operators() {
        let director = with_defaults(Role::Director);
        let op = Actor::Operator(Operator {
            support_grant_school: Some(SCHOOL_A),
        });
        for (action, resource, _) in matrix() {
            let foreign = match resource {
                Resource::School(_) => Resource::School(SCHOOL_B),
                _ => Resource::Student {
                    school_id: SCHOOL_B,
                    student_id: CHILD,
                },
            };
            assert_eq!(
                can(&director, action, &foreign),
                Decision::Deny(DenyReason::OtherSchool),
                "{action:?}"
            );
            // An operator under a support grant reads no 002 field and never writes.
            assert!(!allowed(&op, action, resource), "{action:?}");
        }
    }

    #[test]
    fn the_default_director_and_the_default_administrator() {
        let director = with_defaults(Role::Director);
        let school = Resource::School(SCHOOL_A);
        let student = Resource::Student {
            school_id: SCHOOL_A,
            student_id: CHILD,
        };
        for action in [
            Action::WriteStudents,
            Action::ChangeContactNumber,
            Action::ImportStudents,
            Action::ReviewDuplicates,
        ] {
            assert!(allowed(&director, action, school), "{action:?}");
        }
        assert!(allowed(&director, Action::CallGuardian, student));
        // The default administrator enrols and verifies identity but holds no contact grant.
        let administrator = with_defaults(Role::Administrator);
        assert!(allowed(&administrator, Action::WriteStudents, school));
        assert!(allowed(&administrator, Action::VerifyDeskIdentity, school));
        assert!(!allowed(
            &administrator,
            Action::ChangeContactNumber,
            school
        ));
        assert!(!allowed(&administrator, Action::CallGuardian, student));
    }
}

/// The access matrix of feature 003 (spec FR-021, research R8), one table: every action, every role,
/// with and without grants. Kept apart from the 001 and 002 tests above.
#[cfg(test)]
mod timetable_matrix {
    use super::*;
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    fn block_on<F: Future>(f: F) -> F::Output {
        let mut f = pin!(f);
        let mut cx = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
                return v;
            }
        }
    }

    const SCHOOL_A: Uuid = Uuid::from_u128(0xa);
    const SCHOOL_B: Uuid = Uuid::from_u128(0xb);
    const ME: Uuid = Uuid::from_u128(1);
    const COLLEAGUE: Uuid = Uuid::from_u128(2);
    const CHILD: Uuid = Uuid::from_u128(100);
    const GROUP: Uuid = Uuid::from_u128(200);

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
    }

    fn member(role: Role, grants: &[Permission]) -> Actor {
        Actor::Member(Member {
            school_id: SCHOOL_A,
            membership_id: Uuid::from_u128(7),
            person_id: ME,
            role,
            grants: grants.to_vec(),
        })
    }

    /// Columns: director, administrator, finance officer, teacher, guardian, student.
    const ROLES: [Role; 6] = [
        Role::Director,
        Role::Administrator,
        Role::FinanceOfficer,
        Role::Teacher,
        Role::Guardian,
        Role::Student,
    ];

    fn school() -> Resource {
        Resource::School(SCHOOL_A)
    }

    /// Role-only rows: the answer does not depend on grants or on a relationship.
    fn school_rows() -> Vec<(Action, [bool; 6])> {
        const OFFICE: [bool; 6] = [true, true, false, false, false, false];
        vec![
            (
                Action::ViewCalendar,
                [true, true, false, true, false, false],
            ),
            (Action::ManageCalendar, OFFICE),
            (Action::ManageProgrammes, OFFICE),
            (Action::ManageRooms, OFFICE),
            (Action::ManageInventory, OFFICE),
            (Action::ManageCalendarExceptions, OFFICE),
            (Action::ManageTimetable, OFFICE),
            (Action::ViewDraftTimetable, OFFICE),
            (Action::PublishTimetable, OFFICE),
            (Action::ManageSessionChanges, OFFICE),
            (Action::PublishChanges, OFFICE),
            (Action::ViewStaffDirectory, OFFICE),
            (Action::ManageStaff, OFFICE),
            (Action::ViewGroups, OFFICE),
            (Action::ManageGroups, OFFICE),
            (Action::ManageEnrolments, OFFICE),
            (Action::ViewSchedule, OFFICE),
            (
                Action::ViewOwnSchedule,
                [false, false, false, true, false, false],
            ),
        ]
    }

    #[test]
    fn the_school_level_actions_follow_the_role_whatever_the_grants() {
        for (action, expected) in school_rows() {
            for (role, yes) in ROLES.into_iter().zip(expected) {
                for grants in [&[][..], &Permission::ALL[..]] {
                    let decision = can(&member(role, grants), action, &school());
                    let what = format!("{action:?} for {role:?} with {} grants", grants.len());
                    if yes {
                        assert_eq!(decision, Decision::Allow, "{what}");
                    } else {
                        assert_eq!(
                            decision,
                            Decision::Deny(DenyReason::RoleNotAllowed),
                            "{what}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_draft_is_for_the_office_only() {
        for role in [
            Role::Teacher,
            Role::Student,
            Role::Guardian,
            Role::FinanceOfficer,
        ] {
            assert!(
                !can(
                    &member(role, &Permission::ALL),
                    Action::ViewDraftTimetable,
                    &school()
                )
                .is_allowed(),
                "{role:?}"
            );
        }
        assert!(
            can(
                &member(Role::Administrator, &[]),
                Action::ViewDraftTimetable,
                &school()
            )
            .is_allowed()
        );
    }

    #[test]
    fn the_office_needs_no_delegated_grant_to_run_the_timetable() {
        for (action, expected) in school_rows() {
            if expected[1] {
                assert!(
                    can(&member(Role::Administrator, &[]), action, &school()).is_allowed(),
                    "{action:?}"
                );
            }
        }
    }

    #[test]
    fn a_teacher_reads_only_their_own_staff_record() {
        let own = Resource::Staff {
            school_id: SCHOOL_A,
            person_id: ME,
        };
        let colleague = Resource::Staff {
            school_id: SCHOOL_A,
            person_id: COLLEAGUE,
        };
        let teacher = member(Role::Teacher, &[]);
        assert_eq!(
            can(&teacher, Action::ViewStaffRecord, &own),
            Decision::Allow
        );
        assert_eq!(
            can(&teacher, Action::ViewStaffRecord, &colleague),
            Decision::Deny(DenyReason::RoleNotAllowed)
        );
        let granted = member(Role::Teacher, &Permission::ALL);
        assert!(!can(&granted, Action::ViewStaffRecord, &colleague).is_allowed());
        assert!(!can(&granted, Action::ViewStaffDirectory, &school()).is_allowed());
        for role in [Role::Director, Role::Administrator] {
            assert!(
                can(&member(role, &[]), Action::ViewStaffRecord, &colleague).is_allowed(),
                "{role:?}"
            );
        }
        for role in [Role::Student, Role::Guardian] {
            assert!(
                !can(
                    &member(role, &Permission::ALL),
                    Action::ViewStaffRecord,
                    &own
                )
                .is_allowed(),
                "{role:?}"
            );
            assert!(
                !can(
                    &member(role, &Permission::ALL),
                    Action::ViewStaffRecord,
                    &colleague
                )
                .is_allowed(),
                "{role:?}"
            );
        }
        assert!(
            !can(
                &member(Role::FinanceOfficer, &Permission::ALL),
                Action::ViewStaffRecord,
                &colleague
            )
            .is_allowed()
        );
    }

    #[test]
    fn a_staff_phone_number_needs_contact_visibility_or_is_your_own() {
        let own = Resource::Staff {
            school_id: SCHOOL_A,
            person_id: ME,
        };
        let colleague = Resource::Staff {
            school_id: SCHOOL_A,
            person_id: COLLEAGUE,
        };
        for role in [Role::Director, Role::Administrator] {
            let bare = member(role, &[]);
            let granted = member(role, &[Permission::ContactVisibility]);
            assert_eq!(
                can(&bare, Action::ViewStaffContact, &colleague),
                Decision::Deny(DenyReason::MissingGrant(Permission::ContactVisibility)),
                "{role:?}"
            );
            assert_eq!(
                can(&granted, Action::ViewStaffContact, &colleague),
                Decision::Allow,
                "{role:?}"
            );
            assert_eq!(
                can(&bare, Action::ViewStaffContact, &own),
                Decision::Allow,
                "{role:?}"
            );
        }
        assert!(can(&member(Role::Teacher, &[]), Action::ViewStaffContact, &own).is_allowed());
        assert!(
            !can(
                &member(Role::Teacher, &Permission::ALL),
                Action::ViewStaffContact,
                &colleague
            )
            .is_allowed()
        );
        for role in [Role::Student, Role::Guardian] {
            assert!(
                !can(
                    &member(role, &Permission::ALL),
                    Action::ViewStaffContact,
                    &own
                )
                .is_allowed(),
                "{role:?}"
            );
            assert!(
                !can(
                    &member(role, &Permission::ALL),
                    Action::ViewStaffContact,
                    &colleague
                )
                .is_allowed(),
                "{role:?}"
            );
        }
    }

    /// A relationship fact set: reaches the one child and the one group, for the one person.
    struct Linked;

    impl RelationshipProvider for Linked {
        async fn guardian_can_view_child(&self, p: Uuid, s: Uuid, _on: NaiveDate) -> bool {
            p == ME && s == CHILD
        }
        async fn student_owns_record(&self, p: Uuid, s: Uuid) -> bool {
            p == ME && s == CHILD
        }
        async fn teacher_reaches_group(&self, p: Uuid, g: Uuid, _on: NaiveDate) -> bool {
            p == ME && g == GROUP
        }
    }

    #[test]
    fn a_child_schedule_follows_the_family_link() {
        let child = Resource::Student {
            school_id: SCHOOL_A,
            student_id: CHILD,
        };
        let other = Resource::Student {
            school_id: SCHOOL_A,
            student_id: Uuid::from_u128(101),
        };
        let ask = |role: Role, resource: Resource| {
            block_on(can_with(
                &member(role, &[]),
                Action::ViewChildSchedule,
                &resource,
                &Linked,
                today(),
            ))
        };
        for role in [Role::Director, Role::Administrator] {
            assert!(
                ask(role, child).is_allowed() && ask(role, other).is_allowed(),
                "{role:?}"
            );
        }
        for role in [Role::Guardian, Role::Student] {
            assert!(ask(role, child).is_allowed(), "{role:?}");
            assert_eq!(
                ask(role, other),
                Decision::Deny(DenyReason::NoRelationship),
                "{role:?}"
            );
        }
        // Feature 019: a teacher reaches a pupil of a group they teach (Linked holds no such pupil).
        assert_eq!(
            ask(Role::Teacher, child),
            Decision::Deny(DenyReason::NoRelationship)
        );
        assert_eq!(
            ask(Role::FinanceOfficer, child),
            Decision::Deny(DenyReason::RoleNotAllowed)
        );
        assert_eq!(
            block_on(can_with(
                &member(Role::Guardian, &[]),
                Action::ViewChildSchedule,
                &child,
                &DenyAll,
                today()
            )),
            Decision::Deny(DenyReason::NoRelationship)
        );
    }

    #[test]
    fn a_group_week_is_the_assigned_teachers_and_the_offices() {
        let group = Resource::Group {
            school_id: SCHOOL_A,
            group_id: GROUP,
        };
        let other = Resource::Group {
            school_id: SCHOOL_A,
            group_id: Uuid::from_u128(201),
        };
        let ask = |role: Role, resource: Resource| {
            block_on(can_with(
                &member(role, &[]),
                Action::ViewGroupSchedule,
                &resource,
                &Linked,
                today(),
            ))
        };
        assert!(ask(Role::Teacher, group).is_allowed());
        assert_eq!(
            ask(Role::Teacher, other),
            Decision::Deny(DenyReason::NoRelationship)
        );
        assert!(
            ask(Role::Director, other).is_allowed() && ask(Role::Administrator, other).is_allowed()
        );
        for role in [Role::Guardian, Role::Student, Role::FinanceOfficer] {
            assert_eq!(
                ask(role, group),
                Decision::Deny(DenyReason::RoleNotAllowed),
                "{role:?}"
            );
        }
    }

    #[test]
    fn a_roster_is_the_assigned_teachers_and_the_offices() {
        let group = Resource::Group {
            school_id: SCHOOL_A,
            group_id: GROUP,
        };
        let other = Resource::Group {
            school_id: SCHOOL_A,
            group_id: Uuid::from_u128(201),
        };
        let ask = |role: Role, resource: Resource| {
            block_on(can_with(
                &member(role, &[]),
                Action::ViewRoster,
                &resource,
                &Linked,
                today(),
            ))
        };
        assert!(ask(Role::Teacher, group).is_allowed());
        assert_eq!(
            ask(Role::Teacher, other),
            Decision::Deny(DenyReason::NoRelationship)
        );
        assert!(
            ask(Role::Director, other).is_allowed() && ask(Role::Administrator, other).is_allowed()
        );
        for role in [Role::Guardian, Role::Student, Role::FinanceOfficer] {
            assert!(!ask(role, group).is_allowed(), "{role:?}");
        }
    }

    #[test]
    fn no_003_action_reads_pay() {
        // FR-007: holding `salary_visibility` opens none of the 003 actions.
        let salary_only = [Permission::SalaryVisibility];
        for (action, expected) in school_rows() {
            for (role, yes) in ROLES.into_iter().zip(expected) {
                assert_eq!(
                    can(&member(role, &salary_only), action, &school()).is_allowed(),
                    yes,
                    "{action:?} {role:?}"
                );
            }
        }
        let colleague = Resource::Staff {
            school_id: SCHOOL_A,
            person_id: COLLEAGUE,
        };
        assert!(
            !can(
                &member(Role::Administrator, &salary_only),
                Action::ViewStaffContact,
                &colleague
            )
            .is_allowed()
        );
    }

    #[test]
    fn the_003_actions_are_closed_to_other_schools_and_to_operators() {
        let director = member(Role::Director, &Permission::ALL);
        let op = Actor::Operator(Operator {
            support_grant_school: Some(SCHOOL_A),
        });
        for (action, _) in school_rows() {
            assert_eq!(
                can(&director, action, &Resource::School(SCHOOL_B)),
                Decision::Deny(DenyReason::OtherSchool),
                "{action:?}"
            );
            assert!(
                !can(&op, action, &school()).is_allowed(),
                "{action:?}: an operator reads no timetable record"
            );
        }
        let foreign_staff = Resource::Staff {
            school_id: SCHOOL_B,
            person_id: ME,
        };
        for action in [Action::ViewStaffRecord, Action::ViewStaffContact] {
            assert_eq!(
                can(&director, action, &foreign_staff),
                Decision::Deny(DenyReason::OtherSchool),
                "{action:?}"
            );
            assert!(
                !can(
                    &op,
                    action,
                    &Resource::Staff {
                        school_id: SCHOOL_A,
                        person_id: ME
                    }
                )
                .is_allowed(),
                "{action:?}"
            );
        }
        let foreign_child = Resource::Student {
            school_id: SCHOOL_B,
            student_id: CHILD,
        };
        assert_eq!(
            can(&director, Action::ViewChildSchedule, &foreign_child),
            Decision::Deny(DenyReason::OtherSchool)
        );
    }

    #[test]
    fn a_mismatched_resource_is_denied() {
        let director = member(Role::Director, &Permission::ALL);
        let staff = Resource::Staff {
            school_id: SCHOOL_A,
            person_id: ME,
        };
        assert_eq!(
            can(&director, Action::ManageTimetable, &staff),
            Decision::Deny(DenyReason::WrongResource)
        );
        assert_eq!(
            can(&director, Action::ViewStaffRecord, &school()),
            Decision::Deny(DenyReason::WrongResource)
        );
        assert_eq!(
            can(&director, Action::ViewChildSchedule, &school()),
            Decision::Deny(DenyReason::WrongResource)
        );
    }
}
