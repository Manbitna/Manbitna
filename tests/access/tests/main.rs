//! One test binary for every access suite.
//!
//! Each file under `tests/` used to be its own cargo test target. Every target links `app`, `db` and
//! `domain` into a ~75 MB executable, so 100+ of them filled a target directory with gigabytes per build
//! variant. Keeping them as modules of one target costs one link. Run a suite by module path:
//! `cargo test -p access-tests --test access -- check_in::`.

mod common;
mod invite_anywhere;
mod menu_counts;
mod insurance;
mod pupil_absence_notices;
mod account;
mod activities;
mod attendance_absence;
mod attendance_absence_access;
mod attendance_absent_list;
mod attendance_budget;
mod attendance_contact;
mod attendance_corrections;
mod attendance_cover;
mod attendance_cover_access;
mod attendance_cover_external;
mod attendance_evidence_views;
mod attendance_family_access;
mod attendance_immutability;
mod attendance_isolation;
mod attendance_modes;
mod attendance_no_pay;
mod attendance_office_corrections;
mod attendance_outbox;
mod attendance_outstanding;
mod attendance_purge;
mod attendance_register;
mod attendance_register_access;
mod operator_access;
mod redesign_pages;
mod session_page;
mod attendance_release;
mod attendance_sync;
mod attendance_teacher_of_record;
mod audit_append_only;
mod auth_functions;
mod budget;
mod business_metrics;
mod calendar;
mod check_in;
mod context;
mod conversations;
mod cover_web;
mod direct_messages;
mod data_views;
mod data_views_directories_rest;
mod data_views_queues;
mod data_views_records;
mod data_views_directories_school;
mod demo_copy;
mod demo_dates;
mod demo_erase;
mod demo_functions;
mod demo_isolation;
mod demo_limits;
mod demo_template;
mod desired_sessions_diff;
mod entrance_scan;
mod entry_functions;
mod form_of_address;
mod grants;
mod groups;
mod homes;
mod inbox_access;
mod inbox_attendance;
mod inbox_budget;
mod inbox_followup;
mod inbox_history;
mod inbox_office;
mod inbox_publish;
mod inbox_receive;
mod inbox_students;
mod inbox_threads;
mod invitations;
mod mcp;
mod no_context;
mod no_pay_fields;
mod operator_school_setup;
mod overdue_registers;
mod profile_photos;
mod paper;
mod progress;
mod reconcile;
mod request_context;
mod reviewer_school;
mod revocation;
mod schedule;
mod school_hosts;
mod school_maintenance;
mod session_cancel;
mod session_changes;
mod settings;
mod sign_in_codes;
mod spotlight;
mod spotlight_budget;
mod staff;
mod students_budget;
mod students_constraints;
mod students_duplicates;
mod students_enrol;
mod students_enrol_audit;
mod students_family_isolation;
mod students_functions;
mod students_history;
mod students_import;
mod students_import_audit;
mod students_import_purge;
mod students_isolation;
mod students_lifecycle;
mod students_link_access;
mod students_links;
mod students_no_context;
mod students_numbers;
mod students_people_email;
mod students_read_matrix;
mod students_relationships;
mod students_search;
mod students_write_matrix;
mod suggestions;
mod support;
mod teacher_reach;
mod tenant_isolation;
mod timetable;
mod timetable_changes;
mod timetable_constraints;
mod timetable_isolation;
mod timetable_jobs;
mod timetable_preview;
mod timetable_subjects;
mod tuition;
mod tuition_budget;
mod tuition_ledger;
mod tuition_receipts;
mod usability_015_office;

/// A file under `tests/` that is not declared above would compile nowhere and never run.
#[test]
fn every_suite_file_is_declared_in_this_target() {
    let main = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/main.rs")).unwrap();
    for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "rs") {
            let name = path.file_stem().unwrap().to_str().unwrap();
            assert!(name == "main" || main.contains(&format!("mod {name};")), "tests/{name}.rs is not declared in tests/main.rs");
        }
    }
}

mod notification_content;
mod notifications;

// Foundation 038–040 (2026-12-20)
mod inbox_child_items;

// Foundation 038–040 (2026-12-20): staff alerts
mod staff_alerts;
// 039 exceptional session
mod extra_sessions;
// 038 guardian presence request
mod presence;

// 040 behaviour notes
mod behaviour_notes;

mod notification_center;
mod connect;
mod push_monitoring;
mod releases;
mod voice_lessons;
