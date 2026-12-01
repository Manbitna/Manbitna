package com.manbitna.app.students

import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import com.manbitna.api.students.StudentDetail
import com.manbitna.api.students.StudentsApi
import com.manbitna.app.family.ChildProfileScreen
import com.manbitna.app.guardians.GuardianListScreen
import com.manbitna.app.guardians.GuardianRecordScreen
import com.manbitna.app.home.family.FamilyHomeScreen
import com.manbitna.app.imports.ImportHistoryScreen
import com.manbitna.app.imports.ImportWizardScreen
import com.manbitna.app.imports.ImportWizardViewModel

/** Navigation destinations for feature 002 (T007; parity table in plan.md). */
sealed interface StudentsRoute {
    data object Directory : StudentsRoute
    data object Enrol : StudentsRoute
    data class Record(val studentId: String) : StudentsRoute
    data class Edit(val initial: StudentDetail) : StudentsRoute
    data object GuardianList : StudentsRoute
    data class GuardianRecord(val guardianId: String) : StudentsRoute
    data object Duplicates : StudentsRoute
    data class ImportWizard(val resumeBatchId: String? = null) : StudentsRoute
    data object ImportHistory : StudentsRoute
    data object FamilyHome : StudentsRoute
    data class ChildProfile(val studentId: String) : StudentsRoute
    data object OwnStudentProfile : StudentsRoute
}

/**
 * Self-contained Compose navigation graph for all feature 002 screens (T007).
 * Uses a plain Compose back-stack with zero extra navigation library dependencies.
 */
@Composable
fun StudentsNavGraph(
    api: StudentsApi,
    membershipId: String,
    isOffice: Boolean,
    hasContactVisibility: Boolean,
    startDestination: StudentsRoute = StudentsRoute.Directory,
    modifier: Modifier = Modifier,
) {
    val backStack = remember(startDestination) { mutableStateListOf<StudentsRoute>(startDestination) }
    val current = backStack.last()

    fun push(route: StudentsRoute) {
        backStack.add(route)
    }

    fun pop() {
        if (backStack.size > 1) backStack.removeAt(backStack.lastIndex)
    }

    when (current) {
        StudentsRoute.Directory -> {
            val vm = remember(api, membershipId, isOffice, hasContactVisibility) {
                StudentDirectoryViewModel(api, membershipId, isOffice = isOffice, hasContactVisibility = hasContactVisibility)
            }
            StudentDirectoryScreen(
                viewModel = vm,
                onOpenStudent = { push(StudentsRoute.Record(it)) },
                onEnrolStudent = { push(StudentsRoute.Enrol) },
                onOpenImport = { push(StudentsRoute.ImportWizard()) },
                onOpenDuplicates = { push(StudentsRoute.Duplicates) },
                onBack = if (backStack.size > 1) ::pop else null,
                modifier = modifier,
            )
        }

        StudentsRoute.Enrol -> {
            val vm = remember(api, membershipId, hasContactVisibility) {
                EnrolStudentViewModel(api, membershipId, canEnterPhone = hasContactVisibility)
            }
            EnrolStudentScreen(
                viewModel = vm,
                onEnrolled = { created ->
                    pop()
                    push(StudentsRoute.Record(created.studentId))
                },
                onOpenExistingStudent = { push(StudentsRoute.Record(it)) },
                onBack = ::pop,
                modifier = modifier,
            )
        }

        is StudentsRoute.Record -> {
            StudentRecordScreen(
                api = api,
                membershipId = membershipId,
                studentId = current.studentId,
                onEditStudent = { push(StudentsRoute.Edit(it)) },
                onOpenGuardian = { push(StudentsRoute.GuardianRecord(it)) },
                onBack = ::pop,
                modifier = modifier,
            )
        }

        is StudentsRoute.Edit -> {
            EditStudentScreen(
                api = api,
                membershipId = membershipId,
                initial = current.initial,
                onSaved = { pop() },
                onBack = ::pop,
                modifier = modifier,
            )
        }

        StudentsRoute.GuardianList -> {
            GuardianListScreen(
                api = api,
                membershipId = membershipId,
                hasContactVisibility = hasContactVisibility,
                onOpenGuardian = { push(StudentsRoute.GuardianRecord(it)) },
                onBack = if (backStack.size > 1) ::pop else null,
                modifier = modifier,
            )
        }

        is StudentsRoute.GuardianRecord -> {
            GuardianRecordScreen(
                api = api,
                membershipId = membershipId,
                guardianId = current.guardianId,
                hasContactVisibility = hasContactVisibility,
                onOpenStudent = { push(StudentsRoute.Record(it)) },
                onBack = ::pop,
                modifier = modifier,
            )
        }

        StudentsRoute.Duplicates -> {
            val vm = remember(api, membershipId) { DuplicatesViewModel(api, membershipId) }
            DuplicatesScreen(
                viewModel = vm,
                onOpenStudent = { push(StudentsRoute.Record(it)) },
                onBack = ::pop,
                modifier = modifier,
            )
        }

        is StudentsRoute.ImportWizard -> {
            val vm = remember(api, membershipId, hasContactVisibility, current.resumeBatchId) {
                ImportWizardViewModel(api, membershipId, withPhone = hasContactVisibility).also {
                    current.resumeBatchId?.let(it::resumeBatch)
                }
            }
            ImportWizardScreen(
                viewModel = vm,
                onOpenHistory = { push(StudentsRoute.ImportHistory) },
                onBack = ::pop,
                modifier = modifier,
            )
        }

        StudentsRoute.ImportHistory -> {
            ImportHistoryScreen(
                api = api,
                membershipId = membershipId,
                onOpenBatch = { push(StudentsRoute.ImportWizard(resumeBatchId = it)) },
                onBack = ::pop,
                modifier = modifier,
            )
        }

        StudentsRoute.FamilyHome -> {
            FamilyHomeScreen(
                api = api,
                membershipId = membershipId,
                onOpenChild = { push(StudentsRoute.ChildProfile(it)) },
                modifier = modifier,
            )
        }

        is StudentsRoute.ChildProfile -> {
            ChildProfileScreen(
                api = api,
                membershipId = membershipId,
                studentId = current.studentId,
                onBack = ::pop,
                modifier = modifier,
            )
        }

        StudentsRoute.OwnStudentProfile -> {
            ChildProfileScreen(
                api = api,
                membershipId = membershipId,
                studentId = null,
                onBack = if (backStack.size > 1) ::pop else null,
                modifier = modifier,
            )
        }
    }
}
