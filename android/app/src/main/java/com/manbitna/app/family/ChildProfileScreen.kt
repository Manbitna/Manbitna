package com.manbitna.app.family

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.ChildProfile
import com.manbitna.api.students.StudentsApi
import com.manbitna.app.R
import com.manbitna.app.home.studentRequest
import com.manbitna.app.inbox.ChildItemsSection
import com.manbitna.app.inbox.ChildItemsSource
import com.manbitna.app.students.StudentLabels
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbFacts
import com.manbitna.app.ui.components.mbLtr
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbProfilePortrait
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing

/**
 * Family profile screen (002 T067; US2-4, FR-020):
 * renders either a guardian's linked child (`studentId != null`, calling `GET /children/{id}`)
 * or the student's own profile (`studentId == null`, calling `GET /me/student`).
 * Never displays another guardian, contact number, or link flag.
 */
@Composable
fun ChildProfileScreen(
    api: StudentsApi,
    membershipId: String,
    studentId: String? = null,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    /** 029: opens this pupil's progress; the id is the loaded profile's, so the pupil's own profile has it too. */
    onOpenProgress: ((String) -> Unit)? = null,
    /** 005 FR-033: the school's child-specific items for this child (guardian only), and the way to open one. */
    childItems: ChildItemsSource? = null,
    onOpenChildItem: (String) -> Unit = {},
    /** 059: the child's announced absences (guardian only), and the page with all of them. */
    absences: com.manbitna.app.api.AbsenceNoticesApi? = null,
    onOpenAbsences: () -> Unit = {},
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    var profile by rememberKept("child-profile", membershipId, studentId) { mutableStateOf<ChildProfile?>(null) }
    var error by rememberKept("child-profile-error", membershipId, studentId) { mutableStateOf<String?>(null) }

    LoadEffect("child-profile", membershipId, studentId, failed = { error != null }) {
        val res = studentRequest {
            if (studentId != null) api.getChildProfile(membershipId, studentId)
            else api.getOwnStudentProfile(membershipId)
        }
        when (res) {
            is ApiResult.Ok -> { profile = res.value; error = null }
            is ApiResult.Err -> error = res.problem.title
        }
    }

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        val current = profile
        MbTopBar(
            title = current?.displayName ?: stringResource(
                if (studentId == null) R.string.student_record_title else R.string.family_profile_title,
            ),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )
        if (error != null) MbBanner(kind = MbBannerKind.Error, text = error!!, modifier = Modifier.padding(space.s4))
        if (error == null && current == null) MbSkeleton(modifier = Modifier.padding(space.s4))

        if (current != null) {
            Column(
                modifier = Modifier.weight(1f).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(space.s3),
            ) {
                MbProfilePortrait(current.displayName, current.photo, Modifier.padding(start = space.s4, top = space.s3, end = space.s4))
                if (current.status.isArchived) {
                    MbBanner(
                        kind = MbBannerKind.Info,
                        text = stringResource(R.string.family_child_history_only),
                        modifier = Modifier.padding(horizontal = space.s4),
                    )
                }
                MbStatusChip(
                    kind = MbStatusKind.Neutral,
                    label = stringResource(
                        if (current.status.isArchived) R.string.family_not_enrolled
                        else StudentLabels.status(current.status, current.sex),
                    ),
                    modifier = Modifier.padding(horizontal = space.s4),
                )
                val dates = schoolDates()
                // The name is in the header: here only what it does not say (048).
                val facts = listOfNotNull(
                    stringResource(R.string.students_detail_school_number) to mbLtr(current.schoolNumber),
                    current.sex?.let { stringResource(R.string.students_detail_sex) to stringResource(StudentLabels.sex(it)) },
                    current.dateOfBirth?.let { stringResource(R.string.students_detail_dob) to dates.date(it) },
                    current.relationship?.let {
                        stringResource(R.string.guardians_field_relationship) to stringResource(StudentLabels.relationship(it, current.sex))
                    },
                )
                val latin = current.nameLatin?.takeIf { !current.nameAr.isNullOrBlank() }?.let { stringResource(R.string.students_detail_latin) to mbLtr(it) }
                MbFacts(facts, listOfNotNull(latin), Modifier.padding(horizontal = space.s4))
                onOpenProgress?.let {
                    MbButton(
                        stringResource(R.string.progress_open), { it(current.studentId) }, Modifier.padding(horizontal = space.s4),
                        variant = MbButtonVariant.Tinted, icon = R.drawable.ic_book_open, size = MbButtonSize.Wide,
                    )
                }

                if (absences != null && studentId != null) com.manbitna.app.absencenotices.ChildAbsencesSection(absences, studentId, onOpenAbsences)

                if (childItems != null && studentId != null) ChildItemsSection(childItems, studentId, onOpenChildItem)

                if (current.groups.isNotEmpty()) {
                    MbSectionHeader(text = stringResource(R.string.students_tab_groups))
                    current.groups.forEach { g ->
                        val range = if (g.endsOn == null) {
                            stringResource(R.string.groups_membership_open, g.programmeName, dates.date(g.startsOn))
                        } else {
                            stringResource(R.string.groups_membership_range, g.programmeName, dates.date(g.startsOn), dates.date(g.endsOn!!))
                        }
                        MbListRow(primary = g.groupLabel, secondary = range)
                    }
                }
            }
        }
    }
}
