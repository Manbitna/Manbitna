package com.manbitna.app.home

import androidx.annotation.StringRes
import com.manbitna.app.R

/**
 * The title of the pages that the shell frames (022 FR-001). Pages that draw their own `MbTopBar`
 * (students, schedules, groups, ...) keep their titles; these are the ones that had none and used
 * to sit under a school and role bar.
 */
@StringRes
internal fun framedPageTitle(route: SchoolRoute): Int = when (route.page) {
    SchoolPage.Home -> R.string.home_title
    SchoolPage.NotificationCenter -> R.string.notification_center_title
    SchoolPage.School -> R.string.nav_school
    SchoolPage.Admin -> R.string.nav_administration
    SchoolPage.Account -> com.manbitna.app.account.accountPageTitle(route.id)
    SchoolPage.DemoMailbox -> R.string.demo_mailbox_title
    SchoolPage.PeopleAdmin, SchoolPage.MembershipManage -> R.string.admin_nav_people
    SchoolPage.Settings -> R.string.admin_nav_settings
    SchoolPage.Campuses -> R.string.admin_nav_campuses
    SchoolPage.Grants -> R.string.admin_nav_grants
    SchoolPage.Audit -> R.string.admin_nav_audit
    SchoolPage.Support -> R.string.admin_nav_support
    SchoolPage.Correction -> R.string.register_correct_action
    SchoolPage.ReportMyAbsence -> R.string.android_report_my_absence
    SchoolPage.ReportTeacherAbsence -> R.string.absence_on_behalf_title
    SchoolPage.MyAbsences -> R.string.absence_my_title
    SchoolPage.OfficeAbsences -> R.string.absence_office_title
    SchoolPage.PickAbsentTeacher -> R.string.absence_on_behalf_title
    SchoolPage.MyAbsence, SchoolPage.OfficeAbsence -> R.string.absence_detail_title
    SchoolPage.CoverDesk -> R.string.cover_desk_title
    SchoolPage.CoverOptions -> R.string.cover_options_title
    SchoolPage.CoverHistory -> R.string.cover_history_title
    SchoolPage.Outstanding -> R.string.outstanding_title
    SchoolPage.ReleaseQueue -> R.string.release_queue_title
    SchoolPage.Paper -> R.string.paper_title
    SchoolPage.AbsentPupils -> R.string.contact_absent_title
    SchoolPage.CallGuardian -> R.string.contact_call_sheet_title
    SchoolPage.PupilAttendance -> R.string.pupil_attendance_title
    SchoolPage.AttendanceSettings -> R.string.attendance_settings_title
    SchoolPage.Search -> R.string.search_title
    SchoolPage.Tuition -> R.string.tuition_followup_title
    SchoolPage.TuitionCharge -> R.string.tuition_charge_title
    SchoolPage.TuitionPayer -> R.string.tuition_payer_title
    SchoolPage.ReversePayment -> R.string.tuition_reverse_title
    SchoolPage.RecordPayment -> R.string.tuition_record_payment
    SchoolPage.Statement -> R.string.tuition_statement_title
    SchoolPage.Inventory -> R.string.inventory_title
    SchoolPage.Activities, SchoolPage.Supervision -> R.string.activities_title
    SchoolPage.Suggestions -> R.string.suggestions_title
    SchoolPage.Week -> R.string.week_schedule_title
    SchoolPage.Scan -> R.string.scan_entrance_title
    SchoolPage.Conversations, SchoolPage.ConversationDetail -> R.string.conversations_title
    SchoolPage.StudentProgress -> R.string.progress_destinations
    SchoolPage.Recitation -> R.string.recitation_title
    SchoolPage.PresenceRequest -> R.string.presence_app_title
    SchoolPage.PresenceGroup -> R.string.presence_app_tracking_title
    SchoolPage.PresenceCompose -> R.string.presence_app_compose_title
    SchoolPage.SessionCancellation -> R.string.session_cancel_action
    SchoolPage.PupilAbsences -> R.string.absence_notice_title
    else -> R.string.home_title
}
