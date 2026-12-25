package com.manbitna.app.home

import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.ContactInfo
import com.manbitna.api.students.GuardianLinkView
import com.manbitna.api.students.Relationship
import com.manbitna.api.students.StudentDetail
import com.manbitna.api.students.StudentPermissions
import com.manbitna.api.students.StudentStatus
import com.manbitna.app.R
import com.manbitna.app.api.AbsentPupilItemDto
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.ContactOptionsDto
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.GuardianCallOptionDto
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.api.SessionView
import com.manbitna.app.api.StudentRef
import com.manbitna.app.schedule.ScheduleViewModel
import com.manbitna.app.schedule.TeacherHomeScreen
import com.manbitna.app.ui.theme.MbTheme
import java.lang.reflect.Proxy
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@OptIn(ExperimentalTestApi::class)
@RunWith(AndroidJUnit4::class)
class SchoolWorkNavigationTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Test
    fun officeCallRestoresAndBackReturnsToPupils() {
        val requestedStudents = mutableListOf<String>()
        val api = object : AttendanceApi by unsupportedApi<AttendanceApi>() {
            override suspend fun listAbsentPupils(date: String?, groupId: String?): List<AbsentPupilItemDto> {
                val group = GroupRef("group-1", "Fixture Group")
                return listOf(
                    AbsentPupilItemDto(
                        StudentRef("pupil-1", "Fixture Pupil"), group,
                        AttendanceSessionRef("session-1", group, "2026-12-04", "09:00", "10:00"),
                        "absent", "mark-1", 0,
                    ),
                )
            }

            override suspend fun listContactAttempts(studentId: String): ContactOptionsDto {
                requestedStudents += studentId
                return ContactOptionsDto(
                    listOf(GuardianCallOptionDto("guardian-1", "Fixture Guardian", "mother", 1, true)),
                    emptyList(),
                )
            }
        }
        val restoration = showWork(SchoolAccess("administrator", listOf("contact_visibility")), api)

        compose.onNodeWithText(text(R.string.contact_absent_title)).performClick()
        compose.onNodeWithText("Fixture Pupil · Fixture Group").performClick()
        compose.onNodeWithText("Fixture Guardian").assertIsDisplayed()

        restoration.emulateSavedInstanceStateRestore()
        compose.onNodeWithText("Fixture Guardian").assertIsDisplayed()
        assertEquals(listOf("pupil-1", "pupil-1"), requestedStudents)

        compose.runOnUiThread { compose.activity.onBackPressedDispatcher.onBackPressed() }
        compose.onNodeWithText("Fixture Pupil · Fixture Group").assertIsDisplayed()
    }

    @Test
    fun teacherHomeOpensSelfReportWithoutOfficeActions() {
        val restoration = showWork(SchoolAccess("teacher", listOf("cover_announcements")), unsupportedApi())

        compose.onNodeWithText(text(R.string.cover_desk_title)).assertDoesNotExist()
        compose.onNodeWithText(text(R.string.android_report_my_absence)).performClick()
        compose.onNodeWithText(text(R.string.android_report_my_absence)).assertIsDisplayed()
        compose.onNode(hasSetTextAction()).performTextInput("Fixture draft")
        restoration.emulateSavedInstanceStateRestore()
        compose.onNodeWithText("Fixture draft").assertExists()

        compose.runOnUiThread { compose.activity.onBackPressedDispatcher.onBackPressed() }
        compose.onNodeWithText(text(R.string.android_report_my_absence)).assertIsDisplayed()
    }

    private fun showWork(access: SchoolAccess, api: AttendanceApi): StateRestorationTester {
        val scheduling = object : SchedulingApi by unsupportedApi<SchedulingApi>() {
            override suspend fun getMySessions(from: String, to: String): List<SessionView> = emptyList()
        }
        val scope = navigationScope("fixture-session", "school-1", "membership-1", access.role)
        val drafts = ScopedEntryDrafts()
        return StateRestorationTester(compose).also { restoration ->
            restoration.setContent {
                var saved by rememberSaveable { mutableStateOf(SchoolNavigation(scope).save()) }
                val nav = SchoolNavigation.restore(scope, saved)
                val route = nav.current.route
                val open: (SchoolRoute) -> Unit = { if (access.allows(it.page)) saved = nav.push(it).save() }
                val back = {
                    if (nav.hasPrevious) {
                        drafts.drop(nav.current.key)
                        saved = nav.pop().save()
                    }
                }
                BackHandler(nav.hasPrevious, onBack = back)
                MbTheme(paletteId = "sidr", reducedMotion = true) {
                    key(nav.current.key) {
                        when {
                            route.page == SchoolPage.Home && access.office -> {
                                Column(Modifier.verticalScroll(rememberScrollState())) { OfficeWorkShortcuts(access, open) }
                            }
                            route.page == SchoolPage.Home -> TeacherHomeScreen(
                                vm = remember(scheduling) { ScheduleViewModel(scheduling) },
                                from = "2026-12-04",
                                to = "2026-12-11",
                                scheduleActions = { TeacherWorkShortcuts(access, open) },
                            )
                            else -> CompositionLocalProvider(LocalScreenDraft provides ScreenDraftOwner(drafts, scope, nav.current.key)) {
                                AttendanceWorkDestination(
                                    api, scheduling, "UTC", route, access, open, back,
                                    replace = { saved = nav.pop().push(it).save() },
                                    loadStudentContact = { id ->
                                        check(access.contacts && id == "pupil-1")
                                        ApiResult.Ok(
                                            StudentDetail(
                                                id, "person-1", "fixture-001", nameLatin = "Fixture Pupil",
                                                status = StudentStatus.Enrolled,
                                                guardians = listOf(
                                                    GuardianLinkView(
                                                        "link-1", "guardian-1", "person-2", nameLatin = "Fixture Guardian",
                                                        relationship = Relationship.Mother, priority = 1, startsOn = "2026-01-01",
                                                        contact = ContactInfo(phoneE164 = "+12025550123", phoneDisplay = "+1 202 555 0123"),
                                                    ),
                                                ),
                                                permissions = StudentPermissions(canCall = true),
                                            ),
                                        )
                                    },
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    private fun text(id: Int): String = compose.activity.getString(id)
}

private inline fun <reified T> unsupportedApi(): T =
    Proxy.newProxyInstance(T::class.java.classLoader, arrayOf(T::class.java)) { proxy, method, args ->
        when (method.name) {
            "hashCode" -> System.identityHashCode(proxy)
            "equals" -> proxy === args?.firstOrNull()
            "toString" -> "Strict ${T::class.java.simpleName} fixture"
            else -> error("Unexpected ${T::class.java.simpleName}.${method.name}")
        }
    } as T
