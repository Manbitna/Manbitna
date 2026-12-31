//! Declarative Director MCP tool catalog (all 9 live operational domains) and read-only resources.
//!
//! Every tool maps 1-to-1 onto an existing `/api/v1/m/{membershipId}/...` route in `crate::api`.

use crate::mcp::protocol::{HttpMethod, ResourceDef, ToolDef};

use HttpMethod::{Get, Patch, Post, Put};

macro_rules! read_tool {
    ($name:expr, $path:expr, [$($pp:expr),*], [$($qp:expr),*], $desc:expr) => {
        ToolDef {
            name: $name,
            description: $desc,
            method: Get,
            path: $path,
            path_params: &[$($pp),*],
            query_params: &[$($qp),*],
            read_only: true,
            destructive: false,
            idempotent: true,
        }
    };
}

macro_rules! write_tool {
    ($name:expr, $method:expr, $path:expr, [$($pp:expr),*], $destructive:expr, $desc:expr) => {
        ToolDef {
            name: $name,
            description: $desc,
            method: $method,
            path: $path,
            path_params: &[$($pp),*],
            query_params: &[],
            read_only: false,
            destructive: $destructive,
            idempotent: matches!($method, Put),
        }
    };
}

pub const RESOURCES: &[ResourceDef] = &[
    ResourceDef {
        uri: "manbitna://context",
        name: "Active School & Director Context",
        description: "Active school configuration (timezone, currency, weekend days, language/digit preferences, branding) and the director's active role and permissions.",
        path: "/context",
    },
    ResourceDef {
        uri: "manbitna://home",
        name: "Director Home Summary",
        description: "Live director home KPIs: today's absences, uncovered sessions, outstanding registers, tuition follow-up totals, and unread inbox items.",
        path: "/home/summary",
    },
    ResourceDef {
        uri: "manbitna://today",
        name: "Today's School Operations",
        description: "Today's scheduled sessions, schedule changes, absences, cover status, and attendance progress.",
        path: "/today",
    },
    ResourceDef {
        uri: "manbitna://settings",
        name: "School Settings",
        description: "School identity, curated palette/style branding, timezone, currency, weekend days, and contact settings.",
        path: "/admin/settings",
    },
];

pub const TOOLS: &[ToolDef] = &[
    // -------------------------------------------------------------------------
    // Domain 1: Context, Home & Search (FR-006)
    // -------------------------------------------------------------------------
    read_tool!(
        "school_get_context",
        "/context",
        [],
        [],
        "Get active school settings (timezone, currency, minor units, weekend days, attendance mode, language/digit preferences) and the director's live permissions."
    ),
    read_tool!(
        "school_get_home_summary",
        "/home/summary",
        [],
        [],
        "Get the live director home summary: today's operational counts, attention items, attendance/cover status, tuition summary, and inbox counts."
    ),
    read_tool!(
        "spotlight_search",
        "/spotlight",
        [],
        ["q", "task", "record", "all"],
        "The school's Spotlight field: permitted records, pages and tasks, matched in Arabic in either order and ranked as the apps show them. `record` lists a record's tasks, `task` asks for its target. A date (أمس, غدا, 2/1), a payment amount or the recipients of a message typed in `q` come back as `parts`: a part with a `problem` withholds the rows and its `choices` give the queries to ask next. Nothing is recorded or sent."
    ),
    read_tool!(
        "school_search",
        "/search",
        [],
        ["q", "limit"],
        "Arabic-tolerant global search across students, guardians, staff, groups, rooms, and inventory items in the active school. Matches with or without diacritics and letter variants."
    ),

    read_tool!("notification_center_list", "/notifications", [], ["filter", "cursor"],
        "List authorized notification center alerts for the active director membership."),
    ToolDef {
        name: "notification_center_mark_read",
        description: "Mark one visible alert as read. Requires a commandKey UUID.",
        method: Post,
        path: "/notifications/{alertId}/read",
        path_params: &["alertId"],
        query_params: &[],
        read_only: false,
        destructive: false,
        idempotent: true,
    },
    ToolDef {
        name: "notification_center_mark_all_read",
        description: "Mark all currently visible alerts as read. Requires a commandKey UUID.",
        method: Post,
        path: "/notifications/read-all",
        path_params: &[],
        query_params: &[],
        read_only: false,
        destructive: false,
        idempotent: true,
    },

    read_tool!(
        "notification_preferences_get",
        "/notification-preferences",
        [],
        [],
        "The director's notification categories with the push (`enabled`) and email (`emailEnabled`) switch of each, and `emailAvailable` (the account has a sign-in address)."
    ),
    write_tool!(
        "notification_preferences_set",
        Put,
        "/notification-preferences",
        [],
        false,
        "Switch one of the director's own categories: `category`, `enabled`, `channel` (`push`, the default, or `email`). Push of a mandatory category cannot be changed."
    ),

    // -------------------------------------------------------------------------
    // Domain 2: Students, Guardians, Family Links, Duplicates, Imports & QR (FR-007)
    // -------------------------------------------------------------------------
    read_tool!(
        "students_list",
        "/students",
        [],
        ["q", "view", "status", "group", "guardian", "sort", "cursor", "limit", "insurance", "import"],
        "List or search students in the school directory with optional Arabic-tolerant query `q`. `view` is enrolled, attention, applicant or archived; `group` is a group id, or none for students of no group; `import` is an import batch id; `guardian` is none or unverified; `sort` is name or -name; `insurance` is insured or not-insured. Answers the count of each view and the total."
    ),
    // 049 insurance status
    write_tool!(
        "students_set_insurance",
        Post,
        "/students/insurance",
        [],
        false,
        "Mark students as insured or not insured. Pass `insured` (true or false) and either `ids` (rows of the list) or `all`: true with the list's `q`, `view` and `filters`. Answers how many changed."
    ),
    read_tool!(
        "students_get",
        "/students/{studentId}",
        ["studentId"],
        [],
        "Get a student's full record, linked guardians, and enrolment details. Guardian contact numbers are withheld if `contact_visibility` is not granted."
    ),
    write_tool!(
        "students_create",
        Post,
        "/students",
        [],
        false,
        "Enrol a new student in the active school. Pass student profile fields (e.g. `name_ar`, `name_latin`, `birth_date`, `guardian`, etc.) as JSON. An optional `group_id` puts them in a group from today; a full group needs `capacity_override_reason`."
    ),
    write_tool!(
        "students_update",
        Patch,
        "/students/{studentId}",
        ["studentId"],
        false,
        "Update a student's profile details (names, birth date, notes, form of address)."
    ),
    write_tool!(
        "students_change_status",
        Post,
        "/students/{studentId}/status",
        ["studentId"],
        true,
        "Transition a student's lifecycle status (e.g. withdraw, transfer, graduate, archive, re-enrol) with effective date and audit reason. Approving an applicant needs no reason. With `to` = enrolled, an optional `group_id` puts them in a group from today."
    ),
    read_tool!(
        "students_get_history",
        "/students/{studentId}/history",
        ["studentId"],
        [],
        "Get the immutable status-change and enrolment history of a student."
    ),
    read_tool!(
        "guardians_list",
        "/guardians",
        [],
        ["q", "view", "sort", "cursor", "limit"],
        "List or search guardians in the active school. `view` is all, identity (identity not verified) or unverified (number not verified); `sort` is name or -name. Answers the count of each view and the total."
    ),
    read_tool!(
        "guardians_get",
        "/guardians/{guardianId}",
        ["guardianId"],
        [],
        "Get a guardian's record and linked children."
    ),
    write_tool!(
        "guardians_update",
        Patch,
        "/guardians/{guardianId}",
        ["guardianId"],
        false,
        "Update a guardian's profile details (names, form of address, notes)."
    ),
    write_tool!(
        "guardians_set_number",
        Post,
        "/guardians/{guardianId}/number",
        ["guardianId"],
        false,
        "Add or update a guardian's contact phone number."
    ),
    write_tool!(
        "guardians_verify",
        Post,
        "/guardians/{guardianId}/verify",
        ["guardianId"],
        false,
        "Record desk verification of a guardian's identity/relationship."
    ),
    read_tool!(
        "guardians_merge_review",
        "/guardians/{guardianId}/merge",
        ["guardianId"],
        ["into"],
        "What merging this duplicate guardian into another (`into`) would move: the children, whether flags differ, the account, the pending invitation."
    ),
    write_tool!(
        "guardians_merge",
        Post,
        "/guardians/{guardianId}/merge",
        ["guardianId"],
        true,
        "Merge this duplicate guardian into `into_guardian_id`, today, with a `reason`: links pass to the kept guardian, history and charges stay. `unite_flags` (true or false) is needed when a shared child's flags differ."
    ),
    read_tool!(
        "student_guardians_list",
        "/students/{studentId}/guardians",
        ["studentId"],
        [],
        "List effective-dated guardian links for a student (including primary, payer, and emergency flags)."
    ),
    write_tool!(
        "student_guardians_add",
        Post,
        "/students/{studentId}/guardians",
        ["studentId"],
        false,
        "Link a guardian (existing or new) to a student with effective date, relationship, and primary/payer/emergency flags."
    ),
    write_tool!(
        "student_guardians_change",
        Post,
        "/students/{studentId}/guardians/{guardianId}/change",
        ["studentId", "guardianId"],
        false,
        "Update an active guardian-student link's flags or relationship effective from a date. Taking the payer flag from the only payer needs `new_payer_id` or `confirmations.leave_without_payer`."
    ),
    write_tool!(
        "student_guardians_end",
        Post,
        "/students/{studentId}/guardians/{guardianId}/end",
        ["studentId", "guardianId"],
        true,
        "End a guardian-student link effective from a date with a reason (preserves historical relationship). Ending the only payer needs `new_payer_id` or `confirmations.leave_without_payer`."
    ),
    write_tool!(
        "student_guardians_reorder",
        Post,
        "/students/{studentId}/guardians/reorder",
        ["studentId"],
        false,
        "Reorder a student's emergency/contact guardian priority."
    ),
    read_tool!(
        "guardian_candidates_search",
        "/guardian-candidates",
        [],
        ["q", "student_id"],
        "Search existing guardians as candidates to link to a student."
    ),
    read_tool!(
        "student_duplicates_list",
        "/student-duplicates",
        [],
        ["status"],
        "List candidate duplicate student records awaiting review."
    ),
    write_tool!(
        "student_duplicates_resolve",
        Post,
        "/student-duplicates/resolve",
        [],
        true,
        "Resolve a duplicate student candidate (confirm distinct or merge) with an audit reason."
    ),
    read_tool!(
        "student_imports_list",
        "/student-imports",
        [],
        [],
        "List past and in-progress bulk student/family spreadsheet imports."
    ),
    write_tool!(
        "student_imports_create",
        Post,
        "/student-imports",
        [],
        false,
        "Start a new bulk student/family import job."
    ),
    read_tool!(
        "student_imports_get",
        "/student-imports/{importId}",
        ["importId"],
        [],
        "Get status and summary counts of a student import job."
    ),
    write_tool!(
        "student_imports_upload_chunk",
        Put,
        "/student-imports/{importId}/chunks/{chunkIndex}",
        ["importId", "chunkIndex"],
        false,
        "Upload a parsed chunk of rows to an import job."
    ),
    write_tool!(
        "student_imports_analyse",
        Post,
        "/student-imports/{importId}/analyse",
        ["importId"],
        false,
        "Run validation and duplicate analysis on uploaded import chunks."
    ),
    read_tool!(
        "student_imports_rows",
        "/student-imports/{importId}/rows",
        ["importId"],
        ["status", "cursor", "limit"],
        "Inspect analysed rows and validation/duplicate findings of an import job."
    ),
    write_tool!(
        "student_imports_decisions",
        Post,
        "/student-imports/{importId}/decisions",
        ["importId"],
        false,
        "Record per-row import decisions for flagged duplicates or warnings."
    ),
    write_tool!(
        "student_imports_confirm",
        Post,
        "/student-imports/{importId}/confirm",
        ["importId"],
        false,
        "Confirm an analysed import job ready to apply."
    ),
    write_tool!(
        "student_imports_apply",
        Post,
        "/student-imports/{importId}/apply",
        ["importId"],
        true,
        "Apply a confirmed student/family import job to the school directory."
    ),
    write_tool!(
        "student_imports_cancel",
        Post,
        "/student-imports/{importId}/cancel",
        ["importId"],
        true,
        "Cancel an in-progress student/family import job."
    ),
    write_tool!(
        "attendance_check_in",
        Post,
        "/check-ins",
        [],
        false,
        "Record a student QR attendance card check-in against an active register."
    ),

    // -------------------------------------------------------------------------
    // Domain 3: Staff, Groups, Rooms & Academic Calendar (FR-008)
    // -------------------------------------------------------------------------
    read_tool!(
        "staff_list",
        "/staff",
        [],
        ["q", "kind", "status", "directory", "view", "sort", "cursor", "limit", "insurance"],
        "List or search teachers and employees in the school staff directory. `directory` is teachers or employees; `view` is current, ending (contract ending soon) or ended; `sort` is name or -name; `insurance` is insured or not-insured. Answers the count of each view and the total."
    ),
    // 049 insurance status
    write_tool!(
        "staff_set_insurance",
        Post,
        "/staff/insurance?directory={directory}",
        ["directory"],
        false,
        "Mark teachers or employees (`directory`) as insured or not insured. Pass `insured` (true or false) and either `ids` (rows of the list) or `all`: true with the list's `q`, `view` and `filters`. Answers how many changed."
    ),
    read_tool!(
        "staff_get",
        "/staff/{staffId}",
        ["staffId"],
        [],
        "Get a staff member's full profile, teaching/cover qualifications, availability, and assignments."
    ),
    write_tool!(
        "staff_create",
        Post,
        "/staff",
        [],
        false,
        "Create a new teacher or employee record in the school."
    ),
    write_tool!(
        "staff_update",
        Patch,
        "/staff/{staffId}",
        ["staffId"],
        false,
        "Update a staff member's profile, role/kind, or teaching qualifications."
    ),
    write_tool!(
        "staff_end",
        Post,
        "/staff/{staffId}/end",
        ["staffId"],
        true,
        "End a staff member's active service effective from a date with an audit reason."
    ),
    write_tool!(
        "staff_set_availability",
        Put,
        "/staff/{staffId}/availability",
        ["staffId"],
        false,
        "Replace a teacher's weekly teaching/cover availability windows."
    ),
    write_tool!(
        "staff_set_contact",
        Put,
        "/staff/{staffId}/contact",
        ["staffId"],
        false,
        "Set or update a staff member's personal contact number."
    ),
    read_tool!(
        "groups_list",
        "/groups",
        [],
        ["programme_id", "academic_year_id", "view", "q", "sort", "include_archived"],
        "List student groups/classes. view: active (default) or archived; optional programme, academic year, search and sort (name, -name); answers the counts of each view."
    ),
    read_tool!(
        "groups_get",
        "/groups/{groupId}",
        ["groupId"],
        [],
        "Get a group's details, assigned teachers, and enrolment counts."
    ),
    write_tool!(
        "students_add_to_group",
        Post,
        "/students/groups",
        [],
        false,
        "Add one or more students (`student_ids`) to a group (`group_id`) from a date (`starts_on`, today when left out). Students already in it are skipped; over the capacity needs `capacity_override_reason`."
    ),
    write_tool!(
        "groups_create",
        Post,
        "/groups",
        [],
        false,
        "Create a new student group/class."
    ),
    write_tool!(
        "groups_update",
        Patch,
        "/groups/{groupId}",
        ["groupId"],
        false,
        "Update a group's name, capacity, programme, room, or metadata."
    ),
    write_tool!(
        "groups_archive",
        Post,
        "/groups/{groupId}/archive",
        ["groupId"],
        true,
        "Archive a group (preserves historical sessions and enrolments)."
    ),
    read_tool!(
        "group_teachers_list",
        "/groups/{groupId}/teachers",
        ["groupId"],
        [],
        "List effective-dated teacher assignments for a group."
    ),
    write_tool!(
        "group_teachers_assign",
        Post,
        "/groups/{groupId}/teachers",
        ["groupId"],
        false,
        "Assign a teacher to a group effective from a date."
    ),
    write_tool!(
        "teaching_assignment_end",
        Post,
        "/teaching-assignments/{assignmentId}/end",
        ["assignmentId"],
        true,
        "End a teaching assignment effective from a date."
    ),
    read_tool!(
        "group_enrolments_list",
        "/groups/{groupId}/enrolments",
        ["groupId"],
        ["date", "include_ended"],
        "List effective-dated student enrolments in a group."
    ),
    write_tool!(
        "group_enrolments_add",
        Post,
        "/groups/{groupId}/enrolments",
        ["groupId"],
        false,
        "Enrol a student into a group effective from a date."
    ),
    write_tool!(
        "group_enrolments_transfer",
        Post,
        "/group-enrolments/transfer",
        [],
        false,
        "Transfer a student from one group to another effective from a date."
    ),
    write_tool!(
        "group_enrolments_end",
        Post,
        "/group-enrolments/{enrolmentId}/end",
        ["enrolmentId"],
        true,
        "End a student's group enrolment effective from a date."
    ),
    read_tool!(
        "group_roster_get",
        "/groups/{groupId}/roster",
        ["groupId"],
        ["on", "view", "q"],
        "Get the active student roster of a group on a given date (defaults to today). The office may ask for a view: current, upcoming or ended; a teacher for a view of their class today: all, repetition or absent."
    ),
    read_tool!(
        "student_enrolments_list",
        "/students/{studentId}/enrolments",
        ["studentId"],
        [],
        "List a student's current and historical group enrolments."
    ),
    read_tool!(
        "academic_years_list",
        "/academic-years",
        [],
        [],
        "List the school's academic years and their terms."
    ),
    write_tool!(
        "academic_years_create",
        Post,
        "/academic-years",
        [],
        false,
        "Create a new academic year."
    ),
    write_tool!(
        "academic_years_update",
        Patch,
        "/academic-years/{yearId}",
        ["yearId"],
        false,
        "Update an academic year's name or date boundaries."
    ),
    write_tool!(
        "terms_create",
        Post,
        "/academic-years/{yearId}/terms",
        ["yearId"],
        false,
        "Create a term within an academic year."
    ),
    write_tool!(
        "terms_update",
        Patch,
        "/terms/{termId}",
        ["termId"],
        false,
        "Update an academic term's name or dates."
    ),
    read_tool!(
        "programmes_list",
        "/programmes",
        [],
        ["include_archived"],
        "List the school's educational programmes."
    ),
    write_tool!(
        "programmes_create",
        Post,
        "/programmes",
        [],
        false,
        "Create a new educational programme."
    ),
    write_tool!(
        "programmes_update",
        Patch,
        "/programmes/{programmeId}",
        ["programmeId"],
        false,
        "Update an educational programme."
    ),
    read_tool!(
        "rooms_list",
        "/rooms",
        [],
        ["include_archived", "campus_id"],
        "List school rooms with capacity and campus."
    ),
    write_tool!(
        "rooms_create",
        Post,
        "/rooms",
        [],
        false,
        "Create a new room in the school."
    ),
    write_tool!(
        "rooms_update",
        Patch,
        "/rooms/{roomId}",
        ["roomId"],
        false,
        "Update a room's name, capacity, or campus."
    ),
    write_tool!(
        "rooms_archive",
        Post,
        "/rooms/{roomId}/archive",
        ["roomId"],
        true,
        "Archive a room."
    ),
    read_tool!(
        "calendar_exceptions_list",
        "/calendar-exceptions",
        [],
        ["from", "to", "status"],
        "List academic calendar exceptions (holidays, non-teaching days, special days)."
    ),
    write_tool!(
        "calendar_exceptions_create",
        Post,
        "/calendar-exceptions",
        [],
        false,
        "Draft a new calendar exception (holiday, non-teaching day, or special day)."
    ),
    write_tool!(
        "calendar_exceptions_update",
        Patch,
        "/calendar-exceptions/{exceptionId}",
        ["exceptionId"],
        false,
        "Update a drafted calendar exception."
    ),
    write_tool!(
        "calendar_exceptions_withdraw",
        Post,
        "/calendar-exceptions/{exceptionId}/withdraw",
        ["exceptionId"],
        true,
        "Withdraw a calendar exception."
    ),

    // -------------------------------------------------------------------------
    // Domain 4: Timetables & Daily Schedule (FR-009)
    // -------------------------------------------------------------------------
    read_tool!(
        "timetables_list",
        "/timetables",
        [],
        ["status", "programme_id"],
        "List weekly timetables (in force, draft, scheduled, superseded)."
    ),
    read_tool!(
        "timetables_get",
        "/timetables/{timetableId}",
        ["timetableId"],
        [],
        "Get a weekly timetable and all its slots."
    ),
    write_tool!(
        "timetables_create",
        Post,
        "/timetables",
        [],
        false,
        "Create a new draft weekly timetable."
    ),
    write_tool!(
        "timetables_update",
        Patch,
        "/timetables/{timetableId}",
        ["timetableId"],
        false,
        "Update a draft timetable's title or effective dates."
    ),
    write_tool!(
        "timetables_discard",
        Post,
        "/timetables/{timetableId}/discard",
        ["timetableId"],
        true,
        "Discard an unpublished draft timetable."
    ),
    write_tool!(
        "timetables_withdraw",
        Post,
        "/timetables/{timetableId}/withdraw",
        ["timetableId"],
        true,
        "Withdraw a scheduled timetable before it takes effect."
    ),
    write_tool!(
        "timetable_slots_add",
        Post,
        "/timetables/{timetableId}/slots",
        ["timetableId"],
        false,
        "Add a weekly slot (group, teacher, room, weekday, start/end time, subject) to a draft timetable."
    ),
    write_tool!(
        "timetable_slots_update",
        Patch,
        "/timetable-slots/{slotId}",
        ["slotId"],
        false,
        "Edit an existing slot in a draft timetable."
    ),
    write_tool!(
        "timetable_hours_update",
        Post,
        "/timetables/{timetableId}/hours",
        ["timetableId"],
        false,
        "Change the lesson hours of a draft timetable: `hours` is a list of {wasStart, wasEnd, start, end} (HH:MM); every lesson of an old hour takes the new one."
    ),
    write_tool!(
        "timetable_slots_remove",
        Post,
        "/timetable-slots/{slotId}/remove",
        ["slotId"],
        true,
        "Remove a slot from a draft timetable."
    ),
    read_tool!(
        "timetables_check",
        "/timetables/{timetableId}/check",
        ["timetableId"],
        [],
        "Check a draft timetable for teacher, room, and group conflicts."
    ),
    read_tool!(
        "timetables_projection",
        "/timetables/{timetableId}/projection",
        ["timetableId"],
        ["week"],
        "View a seven-day projection of a draft timetable."
    ),
    write_tool!(
        "timetables_publish_preview",
        Post,
        "/timetables/{timetableId}/publish-preview",
        ["timetableId"],
        false,
        "Preview the sessions that will be created or affected when publishing a draft timetable."
    ),
    write_tool!(
        "timetables_publish",
        Post,
        "/timetables/{timetableId}/publish",
        ["timetableId"],
        true,
        "Publish a draft timetable effective from its start date (past weeks remain unchanged)."
    ),
    read_tool!(
        "staff_free_list",
        "/staff/free",
        [],
        ["weekday", "starts_at", "ends_at", "date", "timetable_id"],
        "Find teachers who are free during a specific weekday/time window."
    ),
    read_tool!(
        "publications_list",
        "/publications",
        [],
        ["limit"],
        "List recent timetable and schedule-change publications."
    ),
    read_tool!(
        "publications_get",
        "/publications/{publicationId}",
        ["publicationId"],
        [],
        "Get details and status of a specific timetable publication."
    ),
    read_tool!(
        "schedule_today",
        "/today",
        [],
        ["date", "view", "q", "teacher", "room", "sort"],
        "Get today's (or a given `date`'s) full school sessions, changes, absences, and cover status. With view (all, late, noteacher, cancelled), the matching rows and the count of every view too."
    ),
    read_tool!(
        "schedule_week",
        "/calendar/week",
        [],
        ["week", "group_id", "staff_id", "student_id", "room_id", "draft_id"],
        "Get the seven-day weekly timetable for the school or filtered by `group_id`, `staff_id`, `student_id`, or `room_id`."
    ),
    read_tool!(
        "sessions_list",
        "/sessions",
        [],
        ["from", "to", "group_id", "staff_id", "room_id", "status"],
        "List dated class sessions with optional date range, group, teacher, room, and status filters."
    ),
    read_tool!(
        "sessions_get",
        "/sessions/{sessionId}",
        ["sessionId"],
        [],
        "Get full details of a single dated class session."
    ),
    read_tool!(
        "student_sessions_list",
        "/students/{studentId}/sessions",
        ["studentId"],
        ["from", "to"],
        "List scheduled sessions for a specific student."
    ),
    read_tool!(
        "group_sessions_list",
        "/groups/{groupId}/sessions",
        ["groupId"],
        ["from", "to"],
        "List scheduled sessions for a specific group."
    ),
    read_tool!(
        "session_changes_list",
        "/session-changes",
        [],
        ["status", "from", "to"],
        "List drafted and published one-off daily schedule changes (cancellations, reschedules, room swaps)."
    ),
    write_tool!(
        "session_changes_create",
        Post,
        "/session-changes",
        [],
        false,
        "Draft a one-off schedule change (cancel, reschedule, room change, or extra session)."
    ),
    write_tool!(
        "session_changes_discard",
        Post,
        "/session-changes/{changeId}/discard",
        ["changeId"],
        true,
        "Discard an unpublished schedule change."
    ),
    write_tool!(
        "changes_publish_preview",
        Post,
        "/changes/publish-preview",
        [],
        false,
        "Preview the impact of publishing pending schedule changes and calendar exceptions."
    ),
    write_tool!(
        "changes_publish",
        Post,
        "/changes/publish",
        [],
        true,
        "Publish pending schedule changes and calendar exceptions. The teachers concerned are always told; the guardians of the affected groups get a notice unless `notify_families` is false."
    ),

    // -------------------------------------------------------------------------
    // Domain 5: Absences, Cover & Student Attendance (FR-010)
    // -------------------------------------------------------------------------
    read_tool!(
        "absences_list",
        "/absences",
        [],
        ["from", "to", "staff_id", "status", "view", "q", "sort", "teacher"],
        "List teacher absences with optional date range, staff, and status filters. With view (reported, confirmed, past), the count of every view too."
    ),
    read_tool!(
        "absences_get",
        "/absences/{absenceId}",
        ["absenceId"],
        [],
        "Get full details of a teacher absence and its affected sessions."
    ),
    write_tool!(
        "absences_report",
        Post,
        "/absences",
        [],
        false,
        "Report a teacher absence (`staff_id`, `starts_at`, `ends_at`, optional `reason`). Entered on a teacher's behalf it is confirmed at once and its sessions can be decided; `late_reason` is needed when one of them has already started."
    ),
    write_tool!(
        "absences_update",
        Patch,
        "/absences/{absenceId}",
        ["absenceId"],
        false,
        "Update a reported teacher absence before confirmation."
    ),
    write_tool!(
        "absences_confirm",
        Post,
        "/absences/{absenceId}/confirm",
        ["absenceId"],
        false,
        "Confirm a reported teacher absence."
    ),
    write_tool!(
        "absences_withdraw",
        Post,
        "/absences/{absenceId}/withdraw",
        ["absenceId"],
        true,
        "Withdraw/cancel a teacher absence with a reason."
    ),
    write_tool!(
        "absences_amend",
        Post,
        "/absences/{absenceId}/amend",
        ["absenceId"],
        false,
        "Amend a confirmed teacher absence (creates a linked audited amendment)."
    ),
    read_tool!(
        "cover_desk_get",
        "/cover/desk",
        [],
        ["from", "to", "date", "view", "q", "sort", "teacher"],
        "Get the cover desk view of uncovered and covered sessions needing attention. With view (todecide, decided), the count of every view too."
    ),
    read_tool!(
        "cover_options_get",
        "/sessions/{sessionId}/cover-options",
        ["sessionId"],
        [],
        "Get ranked eligible cover teacher candidates for an uncovered session."
    ),
    read_tool!(
        "cover_history_get",
        "/sessions/{sessionId}/cover",
        ["sessionId"],
        [],
        "Get the current cover assignment and decision history for a session."
    ),
    write_tool!(
        "cover_decide",
        Put,
        "/sessions/{sessionId}/cover",
        ["sessionId"],
        false,
        "Assign, change, or clear cover for a session (internal teacher, external substitute, or cancel session)."
    ),
    read_tool!(
        "registers_outstanding_list",
        "/registers/outstanding",
        [],
        ["date", "from", "to", "view", "q", "sort", "teacher", "progress"],
        "List attendance registers not yet submitted. With view (today, week, unreminded), the overdue ones with the count of every view."
    ),
    read_tool!(
        "registers_awaiting_release_list",
        "/registers/awaiting-release",
        [],
        ["date"],
        "List submitted attendance registers awaiting manual release to families."
    ),
    read_tool!(
        "register_get",
        "/sessions/{sessionId}/register",
        ["sessionId"],
        ["view", "q"],
        "Inspect a session's attendance register (status, entries, counts, submitter, corrections)."
    ),
    write_tool!(
        "register_sync",
        Post,
        "/sessions/{sessionId}/register/sync",
        ["sessionId"],
        false,
        "Mark or submit attendance entries for an open session register. Changing a mark the school already holds needs `from_mark`, the current mark, on that op; otherwise the op comes back in `conflicts` and nothing is submitted."
    ),
    write_tool!(
        "register_correct",
        Post,
        "/sessions/{sessionId}/register/corrections",
        ["sessionId"],
        true,
        "Record an immutable post-submission attendance correction with a mandatory `reason`."
    ),
    read_tool!(
        "register_history_get",
        "/sessions/{sessionId}/register/history",
        ["sessionId"],
        [],
        "Get the full submission and correction history of an attendance register."
    ),
    write_tool!(
        "register_release",
        Post,
        "/sessions/{sessionId}/register/release",
        ["sessionId"],
        true,
        "Release a submitted attendance register to families."
    ),
    write_tool!(
        "register_remind",
        Post,
        "/sessions/{sessionId}/register/remind",
        ["sessionId"],
        false,
        "Send a reminder to the teacher to submit an outstanding attendance register."
    ),
    read_tool!(
        "attendance_today_get",
        "/attendance/today",
        [],
        ["date"],
        "Get today's attendance summary across the school."
    ),
    read_tool!(
        "attendance_absent_pupils_list",
        "/attendance/absent-pupils",
        [],
        ["date", "group_id", "view", "q", "sort", "group"],
        "List absent pupils for follow-up (with guardian contact reachability if `contact_visibility` is granted). With view (tocall, called, all, announced), the count of every view too. `announced` answers in its own field the pupils whose family announced an absence for the day, with or without a register; the family's reason is never given."
    ),
    // 059 announced absence. Not the `absences_*` tools, which are about teachers.
    read_tool!(
        "pupil_absence_notices_list",
        "/children/{studentId}/absence-notices",
        ["studentId"],
        [],
        "List the absences a pupil's family announced, with their versions, who made them and what can be done. The reason of the absence is private and is never included."
    ),
    write_tool!(
        "pupil_absence_notice_report",
        Post,
        "/children/{studentId}/absence-notices",
        ["studentId"],
        false,
        "Record an absence a family announced to the office: `clientId` (a new UUID), `firstDay` and `lastDay` (YYYY-MM-DD, 14 days at most, up to 60 days ahead), `category` (illness, appointment, family, travel, other) and `channel` (phone or desk). It marks nothing on a register. The result does not repeat the category."
    ),
    write_tool!(
        "pupil_absence_notice_change",
        Put,
        "/absence-notices/{noticeId}",
        ["noticeId"],
        false,
        "Change the days or the category of an announced absence: `version` as listed, `firstDay`, `lastDay`, `category` and a `reason` for the change (no health details). A `stale_version` answer carries the newer state."
    ),
    write_tool!(
        "pupil_absence_notice_cancel",
        Post,
        "/absence-notices/{noticeId}/cancel",
        ["noticeId"],
        true,
        "Cancel an announced absence with a `reason` (no health details) and its `version`. One that already started ends yesterday and keeps its past days."
    ),
    read_tool!(
        "student_attendance_get",
        "/students/{studentId}/attendance",
        ["studentId"],
        ["from", "to"],
        "Get a student's attendance history over a date range."
    ),
    read_tool!(
        "student_contact_attempts_list",
        "/students/{studentId}/contact-attempts",
        ["studentId"],
        ["date"],
        "List logged family follow-up contact attempts for an absent student."
    ),
    write_tool!(
        "student_contact_attempt_start",
        Post,
        "/students/{studentId}/contact-attempts",
        ["studentId"],
        false,
        "Start a family follow-up contact attempt for an absent student."
    ),
    write_tool!(
        "contact_attempt_record_outcome",
        Post,
        "/contact-attempts/{attemptId}/outcome",
        ["attemptId"],
        false,
        "Record the outcome of a family follow-up contact attempt."
    ),
    read_tool!(
        "attendance_settings_get",
        "/admin/attendance-settings",
        [],
        [],
        "Get the school's attendance settings (daily vs per-session mode, excuse conversion roles, release rules, cover coordinator)."
    ),
    write_tool!(
        "attendance_settings_update",
        Put,
        "/admin/attendance-settings",
        [],
        false,
        "Update the school's attendance settings."
    ),

    // -------------------------------------------------------------------------
    // Domain 6: School Inbox & Notices (FR-011)
    // -------------------------------------------------------------------------
    read_tool!(
        "inbox_options_get",
        "/inbox/options",
        [],
        [],
        "Get available notice audience options (groups, roles, recipients) and inbox capabilities."
    ),
    read_tool!(
        "inbox_notices_list",
        "/inbox/notices",
        [],
        ["box", "status", "cursor", "limit"],
        "List school inbox notices (sent, received, archived)."
    ),
    read_tool!(
        "inbox_notice_get",
        "/inbox/notices/{noticeId}",
        ["noticeId"],
        [],
        "Read a notice's full body, audience summary, and acknowledgement status."
    ),
    read_tool!(
        "inbox_notice_recipients_get",
        "/inbox/notices/{noticeId}/recipients",
        ["noticeId"],
        ["view", "cursor", "limit"],
        "Get per-recipient delivery, read, and acknowledgement follow-up status for a sent notice."
    ),
    read_tool!(
        "inbox_notice_history_get",
        "/inbox/notices/{noticeId}/history",
        ["noticeId"],
        [],
        "Get the immutable correction and reminder history of a sent notice."
    ),
    write_tool!(
        "inbox_notice_correct",
        Post,
        "/inbox/notices/{noticeId}/corrections",
        ["noticeId"],
        true,
        "Publish a linked correction to a sent notice (never rewrites the original). A title replaces the current one, blank removes it, omitted keeps it."
    ),
    write_tool!(
        "inbox_notice_archive",
        Post,
        "/inbox/notices/{noticeId}/archive",
        ["noticeId"],
        true,
        "Archive a notice from active inbox lists."
    ),
    write_tool!(
        "inbox_notice_remind",
        Post,
        "/inbox/notices/{noticeId}/reminders",
        ["noticeId"],
        true,
        "Send a follow-up reminder to recipients who have not yet acknowledged a notice."
    ),
    read_tool!(
        "inbox_drafts_list",
        "/inbox/drafts/rows",
        [],
        ["q", "sort", "group", "cursor"],
        "List saved notice drafts, each with its first words and audience. Filter by class (group), search (q)."
    ),
    write_tool!(
        "inbox_drafts_create",
        Post,
        "/inbox/drafts",
        [],
        false,
        "Create a new notice draft (optional title of up to 120 characters, shown on lock screens and in email; body, audience, acknowledgement/reply flags)."
    ),
    read_tool!(
        "inbox_draft_get",
        "/inbox/drafts/{draftId}",
        ["draftId"],
        [],
        "Get a saved notice draft."
    ),
    write_tool!(
        "inbox_draft_update",
        Patch,
        "/inbox/drafts/{draftId}",
        ["draftId"],
        false,
        "Update a saved notice draft, including its optional title."
    ),
    write_tool!(
        "inbox_draft_preview",
        Post,
        "/inbox/drafts/{draftId}/preview",
        ["draftId"],
        false,
        "Preview the resolved verified recipients of a notice draft before publishing."
    ),
    write_tool!(
        "inbox_draft_publish",
        Post,
        "/inbox/drafts/{draftId}/publish",
        ["draftId"],
        true,
        "Publish and send a notice draft to its verified audience (in demo schools, routes only to the demo mailbox)."
    ),
    read_tool!(
        "inbox_threads_list",
        "/inbox/threads",
        [],
        ["status", "cursor", "limit"],
        "List private reply threads in the school inbox."
    ),
    read_tool!(
        "inbox_thread_get",
        "/inbox/threads/{threadId}",
        ["threadId"],
        [],
        "Read all messages and metadata in a private reply thread."
    ),
    write_tool!(
        "inbox_thread_reply",
        Post,
        "/inbox/threads/{threadId}/messages",
        ["threadId"],
        false,
        "Send a reply message in a private inbox thread."
    ),
    write_tool!(
        "inbox_thread_assign",
        Put,
        "/inbox/threads/{threadId}/assignment",
        ["threadId"],
        false,
        "Assign a private inbox thread to a staff member."
    ),
    write_tool!(
        "inbox_thread_resolve",
        Post,
        "/inbox/threads/{threadId}/resolve",
        ["threadId"],
        false,
        "Mark a private inbox thread as resolved."
    ),
    write_tool!(
        "inbox_thread_review",
        Post,
        "/inbox/threads/{threadId}/reviews",
        ["threadId"],
        false,
        "Record a review note on a private inbox thread."
    ),
    // 054 FR-027: the director's own private messages. The reviewed access to other people's is not a tool.
    read_tool!(
        "messages_list",
        "/messages",
        [],
        ["kind", "only", "before"],
        "List the director's own conversations. `kind=private` keeps the private messages with one person."
    ),
    read_tool!(
        "messages_recipients",
        "/messages/recipients",
        [],
        ["q", "cursor"],
        "Find the staff and guardians the director can write to privately. A person with `joined` false cannot be written to yet."
    ),
    read_tool!(
        "conversation_get",
        "/conversations/{conversationId}/changes",
        ["conversationId"],
        ["cursor"],
        "Read a conversation the director is part of: its messages and, with `cursor`, only what changed since."
    ),
    write_tool!(
        "conversation_open_direct",
        Post,
        "/conversations/direct",
        [],
        false,
        "Open the private conversation with one person (`personId`, and `as`: staff or guardian), creating it if needed."
    ),
    write_tool!(
        "conversation_send",
        Post,
        "/conversations/{conversationId}/posts",
        ["conversationId"],
        true,
        "Send a message in a conversation the director is part of (`text`, and a fresh `clientId` UUID)."
    ),
    read_tool!(
        "inbox_settings_get",
        "/inbox/settings",
        [],
        [],
        "Get school inbox settings (reply rules, quiet hours, email alert policy)."
    ),
    write_tool!(
        "inbox_settings_update",
        Put,
        "/inbox/settings",
        [],
        false,
        "Update school inbox settings."
    ),

    // -------------------------------------------------------------------------
    // Domain 7: Family Tuition & Reconciliation (FR-012, requires `tuition` grant)
    // -------------------------------------------------------------------------
    read_tool!(
        "tuition_summary_get",
        "/tuition/summary",
        [],
        [],
        "Get tuition overview totals (billed, collected, overdue, unapplied credit) in exact integer minor units. Requires `tuition` permission."
    ),
    read_tool!(
        "tuition_charges_list",
        "/tuition/charges",
        [],
        ["status", "payer_id", "student_id", "month", "q", "cursor", "limit", "view", "sort", "group", "by"],
        "List tuition charges with optional status, payer, student, month, and search filters. With view and by=family, one row per payer with their overdue total and months. With view (overdue, month, paid, all) the count of every view and the totals too; month is then YYYY-MM and payer_id and student_id are not read. Requires `tuition` permission."
    ),
    read_tool!(
        "tuition_charge_get",
        "/tuition/charges/{chargeId}",
        ["chargeId"],
        [],
        "Get a single tuition charge with its adjustments and payment allocations."
    ),
    write_tool!(
        "tuition_charge_create",
        Post,
        "/tuition/charges",
        [],
        false,
        "Create a single tuition charge or opening balance (integer minor-unit amount)."
    ),
    write_tool!(
        "tuition_charge_adjust",
        Post,
        "/tuition/charges/{chargeId}/adjustments",
        ["chargeId"],
        true,
        "Apply a linked discount, waiver, or correction to a tuition charge with a mandatory `reason` (enforces approval limits)."
    ),
    read_tool!(
        "tuition_fee_schedules_list",
        "/tuition/fee-schedules",
        [],
        [],
        "List active and archived tuition fee schedules."
    ),
    write_tool!(
        "tuition_fee_schedule_create",
        Post,
        "/tuition/fee-schedules",
        [],
        false,
        "Create a new tuition fee schedule (integer minor-unit amount)."
    ),
    write_tool!(
        "tuition_fee_schedule_archive",
        Post,
        "/tuition/fee-schedules/{scheduleId}/archive",
        ["scheduleId"],
        true,
        "Archive a tuition fee schedule."
    ),
    read_tool!(
        "tuition_generation_preview",
        "/tuition/generations/preview",
        [],
        ["month", "schedule_id"],
        "Preview monthly tuition charges that would be generated for a billing period."
    ),
    write_tool!(
        "tuition_generation_run",
        Post,
        "/tuition/generations",
        [],
        true,
        "Generate monthly tuition charges for a billing period."
    ),
    read_tool!(
        "tuition_student_balance_get",
        "/tuition/students/{studentId}",
        ["studentId"],
        [],
        "Get what is owed for one student, per payer, in integer minor units. Requires `tuition` permission."
    ),
    read_tool!(
        "tuition_payer_get",
        "/tuition/payers/{payerId}",
        ["payerId"],
        ["month", "sort"],
        "Get a payer's full statement: charges, payments, unapplied credit, and balance in integer minor units."
    ),
    write_tool!(
        "tuition_payment_record",
        Post,
        "/tuition/payments",
        [],
        false,
        "Record a desk tuition payment (cash/transfer, integer minor-unit amount) with explicit charge allocations or unapplied credit. Send a new uuid as `requestId`: the same one again records nothing twice."
    ),
    write_tool!(
        "tuition_payment_allocate",
        Post,
        "/tuition/payments/{paymentId}/allocations",
        ["paymentId"],
        false,
        "Allocate unapplied credit from an existing payment to specific charges."
    ),
    write_tool!(
        "tuition_payment_reverse",
        Post,
        "/tuition/payments/{paymentId}/reversal",
        ["paymentId"],
        true,
        "Record a linked immutable reversal of a tuition payment with a mandatory `reason`."
    ),
    write_tool!(
        "tuition_refund_record",
        Post,
        "/tuition/refunds",
        [],
        true,
        "Record an immutable refund to a payer with a mandatory `reason`."
    ),
    read_tool!(
        "tuition_reconciliation_get",
        "/tuition/reconciliation",
        [],
        ["from", "to", "method"],
        "Get cash and bank-transfer reconciliation totals for a date range."
    ),
    read_tool!(
        "tuition_settings_get",
        "/tuition/settings",
        [],
        [],
        "Get tuition settings (approval limits, billing defaults)."
    ),
    write_tool!(
        "tuition_settings_update",
        Put,
        "/tuition/settings",
        [],
        false,
        "Update tuition settings."
    ),

    // -------------------------------------------------------------------------
    // Domain 8: School Inventory (FR-013)
    // -------------------------------------------------------------------------
    read_tool!(
        "inventory_options_get",
        "/inventory/options",
        [],
        [],
        "Get inventory filter options (rooms, categories, conditions)."
    ),
    read_tool!(
        "inventory_list",
        "/inventory",
        [],
        ["number", "roomId", "noRoom", "type", "condition", "view"],
        "List numbered school equipment items. view: service (default), good, repair or retired; optional number, room, type filters; answers the counts of each view."
    ),
    read_tool!(
        "inventory_get",
        "/inventory/{itemId}",
        ["itemId"],
        [],
        "Get a numbered equipment item's details and full movement/condition history."
    ),
    write_tool!(
        "inventory_add",
        Post,
        "/inventory",
        [],
        false,
        "Add a single or batch of numbered equipment items to school inventory."
    ),
    write_tool!(
        "inventory_update",
        Put,
        "/inventory/{itemId}",
        ["itemId"],
        false,
        "Move an equipment item to a room or update its condition/details (preserves history)."
    ),
    write_tool!(
        "inventory_change_many",
        Post,
        "/inventory/bulk",
        [],
        true,
        "Move to a room, set the condition of, or retire several equipment items at once, all or none (ids, or all with the list's filters)."
    ),
    write_tool!(
        "inventory_retire",
        Post,
        "/inventory/{itemId}/retire",
        ["itemId"],
        true,
        "Retire an equipment item from active inventory with a reason."
    ),
    write_tool!(
        "inventory_restore",
        Post,
        "/inventory/{itemId}/restore",
        ["itemId"],
        false,
        "Restore a retired equipment item to active inventory."
    ),

    // -------------------------------------------------------------------------
    // School activities (047). Results never carry the families' notes (FR-014).
    // -------------------------------------------------------------------------
    read_tool!(
        "activity_options_get",
        "/activities/options",
        [],
        [],
        "Get the classes, students and possible supervisors an activity can name."
    ),
    read_tool!(
        "activity_list",
        "/activities",
        [],
        ["view"],
        "List school activities with invited, confirmed and supervisor counts. view: upcoming (default), drafts or past."
    ),
    read_tool!(
        "activity_get",
        "/activities/{activityId}",
        ["activityId"],
        [],
        "Get an activity: details, invited students with each family's answer, and supervisors."
    ),
    write_tool!(
        "activity_create",
        Post,
        "/activities",
        [],
        false,
        "Prepare a new activity as a draft. Body: name, place, day, starts, ends, description, bring, consent_required, reply_by, group_ids, student_ids, supervisors [{person_id}]."
    ),
    write_tool!(
        "activity_update",
        Put,
        "/activities/{activityId}",
        ["activityId"],
        true,
        "Replace an activity's details, students and supervisors: send all of them, as activity_get gives them. On a published activity a new day or time asks families and supervisors again and notifies them; ask the director first."
    ),
    write_tool!(
        "activity_publish",
        Post,
        "/activities/{activityId}/publish",
        ["activityId"],
        false,
        "Publish a draft activity. Nothing is sent to families."
    ),
    write_tool!(
        "activity_invite",
        Post,
        "/activities/{activityId}/invitations",
        ["activityId"],
        true,
        "Invite the families of a published activity's students who have not been invited yet. Sends them a notification; safe to repeat."
    ),
    write_tool!(
        "activity_remind",
        Post,
        "/activities/{activityId}/reminders",
        ["activityId"],
        true,
        "Remind the families who have not answered an activity invitation, or one pupil's with student_id."
    ),
    write_tool!(
        "activity_ask_supervisors",
        Post,
        "/activities/{activityId}/supervisor-requests",
        ["activityId"],
        true,
        "Ask the supervisors of a published activity who have not been asked yet. Sends them a notification; safe to repeat."
    ),
    write_tool!(
        "activity_create_group",
        Post,
        "/activities/{activityId}/groups",
        ["activityId"],
        true,
        "Create a published activity's group chat, moderated by you, or keep the one already there. Body: kind, supervisors or families. The families group holds the guardians of the participating pupils; ask the director before creating it."
    ),
    write_tool!(
        "activity_record_supervisor_reply",
        Post,
        "/activities/{activityId}/supervisor-record",
        ["activityId"],
        false,
        "Record a supervisor's reply taken by phone or in person. Body: client_id, supervisor_id (from activity_get), accepted (true or false)."
    ),
    write_tool!(
        "activity_cancel",
        Post,
        "/activities/{activityId}/cancel",
        ["activityId"],
        true,
        "Cancel a published activity with a short reason. Everyone invited or asked to supervise is notified. It cannot be undone; ask the director first. Body: reason."
    ),
    write_tool!(
        "activity_discard",
        HttpMethod::Delete,
        "/activities/{activityId}",
        ["activityId"],
        true,
        "Discard a draft activity."
    ),
    write_tool!(
        "activity_record_answer",
        Post,
        "/activities/{activityId}/answers",
        ["activityId"],
        false,
        "Record a family's answer taken by phone or at the desk. Body: client_id, student_id, answer (agree or decline), guardian_id, channel (phone or desk)."
    ),

    // -------------------------------------------------------------------------
    // Domain 9: Administration, Settings, Support Grants & Audit (FR-014)
    // -------------------------------------------------------------------------
    read_tool!(
        "admin_people_list",
        "/admin/people",
        [],
        ["q", "view", "show", "role", "status", "cursor", "insurance"],
        "List school people, active/invited/ended memberships, and pending invitations. `view`: all, without-email, address-unset or invited, with a count of each; `show`: staff, guardians, students or all; `insurance` is insured or not-insured."
    ),
    // 049 insurance status
    write_tool!(
        "admin_people_set_insurance",
        Post,
        "/admin/people/insurance",
        [],
        false,
        "Mark people who are students or staff as insured or not insured. Pass `insured` (true or false) and either `ids` (rows of the list) or `all`: true with the list's `q`, `view` and `filters`. Answers how many changed."
    ),
    write_tool!(
        "admin_person_create",
        Post,
        "/admin/people",
        [],
        false,
        "Create a new person record in the school."
    ),
    write_tool!(
        "admin_person_set_email",
        Put,
        "/admin/people/{personId}/email",
        ["personId"],
        false,
        "Set or update a person's email address."
    ),
    write_tool!(
        "admin_invitation_create",
        Post,
        "/admin/invitations",
        [],
        false,
        "Invite a person to a role in the school (in demo schools, lands in the demo mailbox)."
    ),
    ToolDef {
        query_params: &["preview"],
        ..write_tool!(
            "admin_invitation_bulk",
            Post,
            "/admin/invitations/bulk",
            [],
            false,
            "Invite many guardians at once and email each of them. Give exactly one of person_ids, student_ids (their current guardians) or group_id (the guardians of its pupils). Call with preview=true first: it sends nothing and counts who is invited today, held until tomorrow by the daily email limit, or skipped and why. Show that to the user and send only after they confirm. A call invites at most 50: pass `remaining` back as person_ids until it is empty."
        )
    },
    write_tool!(
        "admin_invitation_resend",
        Post,
        "/admin/invitations/{invitationId}/resend",
        ["invitationId"],
        false,
        "Resend a pending school invitation."
    ),
    write_tool!(
        "admin_invitation_revoke",
        Post,
        "/admin/invitations/{invitationId}/revoke",
        ["invitationId"],
        true,
        "Revoke a pending school invitation."
    ),
    write_tool!(
        "admin_membership_end",
        Post,
        "/admin/memberships/{targetMembershipId}/end",
        ["targetMembershipId"],
        true,
        "End a person's school membership effective from a date with an audit reason (revokes access immediately)."
    ),
    write_tool!(
        "admin_membership_end_sessions",
        Post,
        "/admin/memberships/{targetMembershipId}/end-sessions",
        ["targetMembershipId"],
        true,
        "Terminate all active sessions for a school member."
    ),
    read_tool!(
        "admin_grants_list",
        "/admin/grants",
        [],
        [],
        "List sensitive permission grants (`manage_roles`, `tuition`, `contact_visibility`, `salary_visibility`) and delegated grants."
    ),
    write_tool!(
        "admin_grant_create",
        Post,
        "/admin/grants",
        [],
        true,
        "Grant a sensitive permission or delegated scope to a school membership (audited)."
    ),
    write_tool!(
        "admin_grant_revoke",
        Post,
        "/admin/grants/{grantId}/revoke",
        ["grantId"],
        true,
        "Revoke a permission grant immediately (audited)."
    ),
    read_tool!(
        "admin_settings_get",
        "/admin/settings",
        [],
        [],
        "Get the school's settings, curated palette/style branding, timezone, currency, and contact details."
    ),
    write_tool!(
        "admin_settings_update",
        Patch,
        "/admin/settings",
        [],
        false,
        "Update school settings and curated branding (only curated Manbitna palettes and styles are accepted)."
    ),
    read_tool!(
        "admin_campuses_list",
        "/admin/campuses",
        [],
        [],
        "List the school's campuses."
    ),
    write_tool!(
        "admin_campus_create",
        Post,
        "/admin/campuses",
        [],
        false,
        "Create a new campus for the school."
    ),
    write_tool!(
        "admin_campus_archive",
        Post,
        "/admin/campuses/{campusId}/archive",
        ["campusId"],
        true,
        "Archive a campus."
    ),
    read_tool!(
        "admin_audit_list",
        "/admin/audit",
        [],
        ["action", "entity_type", "actor_membership_id", "from", "to", "cursor", "limit"],
        "Query the school's append-only audit trail (who, what, when, why)."
    ),

    // -------------------------------------------------------------------------
    // 039 exceptional session (contracts/mcp-tools.md)
    // -------------------------------------------------------------------------
    read_tool!(
        "extra_sessions_list",
        "/extra-sessions",
        [],
        ["period", "from", "filter", "view", "date", "group", "sort"],
        "List exceptional extra sessions for `period` week (default), month or all, around `from` (YYYY-MM-DD, default today), with optional `filter` unseen, teachers, office or cancelled; includes the period summary (count, by teachers, minutes). With view (upcoming, unseen, past), the matching rows and the count of every view instead of the period's sessions."
    ),
    read_tool!(
        "extra_session_get",
        "/extra-sessions/{sessionId}",
        ["sessionId"],
        [],
        "Get one extra session with its availability check (all names), reason and history."
    ),
    ToolDef {
        name: "extra_session_check",
        description: "Check an extra session before adding or editing it, without saving anything: pass `group_id`, `date` (YYYY-MM-DD), `start` and `end` (HH:MM), `type_id`, optional `teacher_id`, `room_id` and `session_id` (the session being edited). Returns blocks and warnings, free rooms and teachers (free first).",
        method: Post,
        path: "/extra-sessions/check",
        path_params: &[],
        query_params: &[],
        read_only: true,
        destructive: false,
        idempotent: true,
    },
    write_tool!(
        "extra_session_add",
        Post,
        "/extra-sessions",
        [],
        false,
        "Add an exceptional extra session for a group: `group_id`, `date`, `start`, `end`, `type_id`, optional `teacher_id`, `room_id`, `note`, `reason`. Live at once (families are told), or a draft with `draft: true`. A hard block returns the check."
    ),
    write_tool!(
        "extra_session_edit",
        Patch,
        "/extra-sessions/{sessionId}",
        ["sessionId"],
        false,
        "Edit an extra session before it starts: any of `date`, `start`, `end`, `room_id` (null: no room), `teacher_id`, `type_id`, `note` (null clears), optional `reason`."
    ),
    write_tool!(
        "extra_session_cancel",
        Post,
        "/extra-sessions/{sessionId}/cancel",
        ["sessionId"],
        true,
        "Cancel an extra session before it starts, with an optional `reason`; the families get the cancellation follow-up."
    ),
    write_tool!(
        "extra_session_mark_seen",
        Post,
        "/extra-sessions/{sessionId}/seen",
        ["sessionId"],
        false,
        "Mark one extra session added by a teacher as seen by you."
    ),
    write_tool!(
        "extra_sessions_mark_all_seen",
        Post,
        "/extra-sessions/seen-all",
        [],
        false,
        "Mark every extra session you have not seen yet as seen by you."
    ),
    read_tool!(
        "extra_session_types_list",
        "/extra-session-types",
        [],
        ["all"],
        "List every extra-session type of the school with its state, hidden ones included (`all` defaults to true; `false`: the add form's active types only)."
    ),
    write_tool!(
        "extra_session_type_add",
        Post,
        "/extra-session-types",
        [],
        false,
        "Add an extra-session type with `label` (1 to 40 characters); the school keeps 1 to 12 active types."
    ),
    write_tool!(
        "extra_session_type_rename",
        Patch,
        "/extra-session-types/{typeId}",
        ["typeId"],
        false,
        "Rename an extra-session type: `label` (1 to 40 characters)."
    ),
    write_tool!(
        "extra_session_type_hide",
        Patch,
        "/extra-session-types/{typeId}",
        ["typeId"],
        false,
        "Hide an extra-session type from the add form; sessions that use it keep it. At least one type stays active."
    ),
    write_tool!(
        "extra_session_type_show",
        Patch,
        "/extra-session-types/{typeId}",
        ["typeId"],
        false,
        "Show a hidden extra-session type again; at most 12 types are active."
    ),
    // -------------------------------------------------------------------------
    // 038 guardian presence request (FR-039). Urgent requests never carry their reason here.
    // Calls about a request use `student_contact_attempt_start` with `purpose: presence_request`
    // and `presence_request_id`, then `contact_attempt_record_outcome` (contact permission).
    // -------------------------------------------------------------------------
    read_tool!(
        "presence_list",
        "/presence-requests",
        [],
        ["state", "view", "q", "sort", "date", "group"],
        "List presence requests (state open or closed), one row per pupil, sorted by what needs action. Urgent requests carry no reason. With view (noanswer, answered, closed), the count of every view too."
    ),
    read_tool!(
        "presence_get",
        "/presence-requests/{requestId}",
        ["requestId"],
        [],
        "Read one presence request with its guardians' answers and full history. An urgent request's reason is omitted; read it on the web or phone."
    ),
    read_tool!(
        "presence_group_get",
        "/presence-request-groups/{groupId}",
        ["groupId"],
        [],
        "Read the group request of a cancelled session: counts by answer and one row per pupil."
    ),
    read_tool!(
        "presence_recipients_preview",
        "/students/{studentId}/presence-requests/recipients",
        ["studentId"],
        ["urgency"],
        "Preview a pupil's guardians for a presence request (urgency urgent or nonUrgent): default selection and app/number flags, no phone numbers."
    ),
    write_tool!(
        "presence_send",
        Post,
        "/students/{studentId}/presence-requests",
        ["studentId"],
        false,
        "Send a presence request for one pupil: urgency, reason (urgent: teacherAbsent, medicalEmergency, programmeFinished), note, or subject, message, slotPolicy, slots and replyBy (nonUrgent); recipientGuardianIds."
    ),
    write_tool!(
        "presence_remind",
        Post,
        "/presence-requests/{requestId}/reminders",
        ["requestId"],
        false,
        "Remind the guardians of a presence request who have not answered. Answers how many were reminded and how many are unreachable and must be called; when nobody can be reached nothing is recorded."
    ),
    write_tool!(
        "presence_handover_record",
        Post,
        "/presence-requests/{requestId}/handover",
        ["requestId"],
        false,
        "Record who collected the pupil (collectorKind guardian with guardianId, namedPerson, or other with collectorName) and close the urgent request."
    ),
    write_tool!(
        "presence_close",
        Post,
        "/presence-requests/{requestId}/close",
        ["requestId"],
        false,
        "Close a settled non-urgent presence request (meeting held or arranged)."
    ),
    write_tool!(
        "presence_cancel",
        Post,
        "/presence-requests/{requestId}/cancel",
        ["requestId"],
        true,
        "Cancel an open presence request with a required reason; guardians of an urgent request are told it is cancelled."
    ),
    // 066 FR-047: changing lessons from the week. The same API, rules and record as the screens; a change is
    // confirmed with the fingerprints of its preview, so a preview cannot be skipped.
    read_tool!(
        "timetable_week_get",
        "/timetable/week",
        [],
        ["week", "subject", "subjectId"],
        "The week the office can change: days, lesson hours and lessons with their `sessionId`, group, teacher, room and `fingerprint`. `week` is any date in it (YYYY-MM-DD); `subject` is school (default), group, teacher or room, with `subjectId`."
    ),
    read_tool!(
        "lesson_change_options",
        "/timetable/lessons/{sessionId}/options",
        ["sessionId"],
        ["week"],
        "Where one lesson fits in the week, what it could be swapped with, why other times do not fit, and the free and busy teachers and rooms."
    ),
    write_tool!(
        "lesson_change_preview",
        Post,
        "/timetable/changes/preview",
        [],
        false,
        "What a change would do, for this time only and for every week. `action`: move (with `sessionId`, `date`, `start`, `end`), teacher (`teacherId`), room (`roomId`), swap (`withSessionId`) or cancel (every week only). Writes nothing. Show it to the person before applying."
    ),
    write_tool!(
        "lesson_change_apply",
        Post,
        "/timetable/changes",
        [],
        true,
        "Apply a previewed change at once and tell those concerned. Pass the same fields as `lesson_change_preview`, its `fingerprints`, a new UUID as `clientId`, `scope` (once or weekly), `notifyFamilies`, and `singleChanges` (keep or replace). Repeating a clientId writes nothing more."
    ),
    read_tool!(
        "lesson_changes_list",
        "/timetable/changes",
        [],
        ["cursor"],
        "Recent changes to lessons that have not started, newest first, each as a sentence, with whether it can be undone."
    ),
    write_tool!(
        "lesson_change_undo",
        Post,
        "/timetable/changes/{changeId}/undo",
        ["changeId"],
        true,
        "Undo one recent change, as a new record. Pass a new UUID as `clientId`."
    ),
    // 038 FR-063: cancelling a dated session. `…/cancellation/seen` is left out: it only clears the
    // home's card for whoever opened the session on a screen.
    read_tool!(
        "session_cancel_preview",
        "/sessions/{sessionId}/cancellation",
        ["sessionId"],
        [],
        "Before cancelling a dated session: whether it can be cancelled and why not, its `revision`, whether a reason is required, the families' notice with its number of guardians, and the pupils whose guardians could be asked to collect them. Writes nothing."
    ),
    write_tool!(
        "session_cancel",
        Post,
        "/sessions/{sessionId}/cancellation",
        ["sessionId"],
        true,
        "Cancel one dated session at once. Call `session_cancel_preview` first and pass its `revision`, a new UUID as `cancellationId`, `reason` (teacherAbsence, schoolCircumstance, tooFewPupils, or other with `reasonText`), `notifyFamilies` and `callGuardians` (asks guardians to collect their children now), optional `waitingPlace`. Families cannot un-receive a message; repeating a cancellationId writes nothing more."
    ),
    write_tool!(
        "session_restore",
        Post,
        "/sessions/{sessionId}/restoration",
        ["sessionId"],
        false,
        "Restore a cancelled session before its start time; the guardians told of the cancellation are told it takes place."
    ),
    write_tool!(
        "session_call_guardians",
        Post,
        "/sessions/{sessionId}/presence-group",
        ["sessionId"],
        false,
        "Ask the guardians to collect their children after a session was cancelled, until its end time: optional `waitingPlace`. Returns the group request to follow with `presence_group_get`."
    ),
    // -------------------------------------------------------------------------
    // 040 behaviour notes (040 FR-038; contracts/mcp-tools.md)
    //
    // Excluded under 026 FR-019:
    // - Dialling a call: a phone action on the director's device. The call's outcome is recorded
    //   with `record_behaviour_contact_outcome`.
    // - `exportBehaviourNotes` (the director's CSV, FR-031a): a file download; over MCP the director
    //   reads notes through the reading tools, each read recorded in the note's history.
    // School search (`school_search`) never matches note text or motives (FR-031).
    // -------------------------------------------------------------------------
    read_tool!(
        "list_behaviour_notes",
        "/behaviour-notes",
        [],
        ["unread", "kind", "followUp", "groupId", "authorId", "cursor"],
        "List the school's behaviour notes about pupils, newest first, 50 a page: kind (praise, concern, incident), unread, followUp, groupId, authorId; `next` is the cursor of the next page. Includes unread, open-incident and due follow-up counts."
    ),
    read_tool!(
        "get_behaviour_note",
        "/behaviour-notes/{noteId}",
        ["noteId"],
        [],
        "Read one behaviour note with its versions, history and the family's states. Opening it records a staff read in the note's history, as on the web."
    ),
    read_tool!(
        "list_student_behaviour_notes",
        "/students/{studentId}/behaviour-notes",
        ["studentId"],
        [],
        "A pupil's behaviour notes, newest first, with the current term's counts by kind."
    ),
    read_tool!(
        "get_behaviour_compose",
        "/students/{studentId}/behaviour-notes/compose",
        ["studentId"],
        [],
        "Before writing a behaviour note about a pupil: the kinds and their preset motives (keys and labels worded for this pupil) and how many guardians would receive it."
    ),
    ToolDef {
        name: "preview_behaviour_notes",
        description: "Preview the family's copy of a behaviour note for each pupil, worded for each child, without writing anything. Same body as `send_behaviour_notes`.",
        method: Post,
        path: "/behaviour-notes/preview",
        path_params: &[],
        query_params: &[],
        read_only: true,
        destructive: false,
        idempotent: true,
    },
    read_tool!(
        "get_behaviour_forward_preview",
        "/behaviour-notes/{noteId}/forward",
        ["noteId"],
        [],
        "Before forwarding a note to the family: the guardians it would reach (name and relationship, all ticked) and the family's copy."
    ),
    write_tool!(
        "send_behaviour_notes",
        Post,
        "/behaviour-notes",
        [],
        true,
        "Write a behaviour note, one per pupil: `notes` [{clientNoteId (new UUID), studentId}], `kind`, `motives` (preset keys from get_behaviour_compose, at least one), optional `text` (max 280; required with the «other» motive), `audience` (direction, guardians or both). A family cannot un-receive a note sent to guardians. Repeating a clientNoteId returns the same note."
    ),
    write_tool!(
        "correct_behaviour_note",
        Post,
        "/behaviour-notes/{noteId}/corrections",
        ["noteId"],
        false,
        "Correct your own behaviour note while it may still be changed: `kind`, `motives`, optional `text`, `reason`, `expectedVersion` (the current version). The family, if it has the note, is asked to acknowledge the correction."
    ),
    write_tool!(
        "withdraw_behaviour_note",
        Post,
        "/behaviour-notes/{noteId}/withdraw",
        ["noteId"],
        true,
        "Withdraw a behaviour note for good, with a `reason`. Final; nothing is sent."
    ),
    write_tool!(
        "acknowledge_behaviour_note",
        Post,
        "/behaviour-notes/{noteId}/acknowledge",
        ["noteId"],
        false,
        "Mark a behaviour note as seen by the direction (the author sees it)."
    ),
    write_tool!(
        "forward_behaviour_note",
        Post,
        "/behaviour-notes/{noteId}/forward",
        ["noteId"],
        true,
        "Forward a note written to the direction to the pupil's family, unchanged: `guardianIds` (from get_behaviour_forward_preview), optional `directionWord`, `ackRequested`. A family cannot un-receive it."
    ),
    write_tool!(
        "set_behaviour_follow_up",
        Put,
        "/behaviour-notes/{noteId}/follow-up",
        ["noteId"],
        false,
        "Set (`on`: YYYY-MM-DD), close as done (`done`: true) or cancel (neither) the follow-up of a note. A reminder for the direction only."
    ),
    write_tool!(
        "record_behaviour_contact_outcome",
        Post,
        "/behaviour-notes/{noteId}/contact-outcome",
        ["noteId"],
        false,
        "Record the outcome of a call to a guardian about a note: `guardianId`, `outcome` (reached, no_answer, wrong_number, left_message), optional `note`. Needs the contact permission."
    ),
    read_tool!(
        "list_behaviour_staff_messages",
        "/behaviour-notes/{noteId}/staff-messages",
        ["noteId"],
        [],
        "The messages between the direction and the note's author."
    ),
    write_tool!(
        "send_behaviour_staff_message",
        Post,
        "/behaviour-notes/{noteId}/staff-messages",
        ["noteId"],
        false,
        "Reply to the note's author (or the direction): `id` (new UUID), `text` (max 1000)."
    ),
];

pub fn find_tool(name: &str) -> Option<&'static ToolDef> {
    TOOLS.iter().find(|t| t.name == name)
}

pub fn find_resource(uri: &str) -> Option<&'static ResourceDef> {
    RESOURCES.iter().find(|r| r.uri == uri)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn catalog_tools_are_unique_well_formed_and_valid_schemas() {
        assert!(TOOLS.len() >= 150, "expected full director parity catalog, got {}", TOOLS.len());
        let mut names = HashSet::new();
        for tool in TOOLS {
            assert!(names.insert(tool.name), "duplicate tool name `{}`", tool.name);
            assert!(!tool.description.trim().is_empty(), "empty description for `{}`", tool.name);
            assert!(tool.path.starts_with('/'), "path must start with `/` for `{}`", tool.name);
            for &pp in tool.path_params {
                let needle = format!("{{{pp}}}");
                assert!(
                    tool.path.contains(&needle),
                    "tool `{}` declares path_param `{pp}` missing from `{}`",
                    tool.name,
                    tool.path
                );
            }
            // Ensure no undeclared `{...}` placeholders remain in path.
            let mut rest = tool.path;
            while let Some(start) = rest.find('{') {
                let end = rest[start..].find('}').expect("unclosed brace in path");
                let placeholder = &rest[start + 1..start + end];
                assert!(
                    tool.path_params.contains(&placeholder),
                    "tool `{}` has undeclared placeholder `{{{placeholder}}}` in `{}`",
                    tool.name,
                    tool.path
                );
                rest = &rest[start + end + 1..];
            }
            let json = tool.to_mcp_json();
            assert_eq!(json["name"], tool.name);
            assert_eq!(json["inputSchema"]["type"], "object");
        }
    }

    #[test]
    fn catalog_resources_are_unique_and_well_formed() {
        let mut uris = HashSet::new();
        for r in RESOURCES {
            assert!(uris.insert(r.uri), "duplicate resource uri `{}`", r.uri);
            assert!(r.uri.starts_with("manbitna://"));
            assert!(r.path.starts_with('/'));
            let json = r.to_mcp_json();
            assert_eq!(json["uri"], r.uri);
            assert_eq!(json["mimeType"], "application/json");
        }
    }
}
