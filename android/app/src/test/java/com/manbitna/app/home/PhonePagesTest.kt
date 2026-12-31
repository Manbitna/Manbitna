package com.manbitna.app.home

import android.content.Context
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.LayoutDirection
import androidx.test.core.app.ApplicationProvider
import com.manbitna.api.inbox.generated.models.ChildItem
import com.manbitna.app.R
import com.manbitna.app.api.ActivitiesApi
import com.manbitna.app.api.FamilyActivity
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.students.FakeStudentsApi
import com.manbitna.app.api.GroupSummary
import com.manbitna.app.api.MenuCounts
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.attendance.MyRegistersScreen
import com.manbitna.app.attendance.RegisterViewModel
import com.manbitna.app.checkin.CameraProblem
import com.manbitna.app.checkin.CheckInState
import com.manbitna.app.checkin.ScanContent
import com.manbitna.app.followup.QueueScreen
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.groups.GroupsListScreen
import com.manbitna.app.groups.GroupsViewModel
import com.manbitna.app.home.family.FamilyHomeContent
import com.manbitna.app.home.family.FamilyHomeData
import com.manbitna.app.home.family.schoolWeek
import com.manbitna.app.presence.FakePresenceApi
import com.manbitna.app.presence.OfficeTrackingScreen
import com.manbitna.app.presence.OfficeTrackingViewModel
import com.manbitna.app.ui.components.LocalMbShell
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbShell
import com.manbitna.app.ui.theme.MbTheme
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId

/** Issue 165: pages reached from the phone's bar load, keep their tabs, and say how to go on when something is refused. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
// Real graphics: a click inside a card is tested against its rounded corners.
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class PhonePagesTest {
    @get:Rule
    val rule = createComposeRule()

    private val context: Context = ApplicationProvider.getApplicationContext()
    private val today = LocalDate.parse("2026-12-20")

    private fun text(@StringRes id: Int) = rule.onNodeWithText(context.getString(id))

    private fun show(content: @Composable () -> Unit) =
        rule.setContent { MbTheme(layoutDirection = LayoutDirection.Rtl, reducedMotion = true, content = content) }

    /** The shell of a page of the bar, as `SignedInSchool` gives it. */
    @Composable
    private fun Tabbed(access: SchoolAccess, page: SchoolPage, content: @Composable () -> Unit) = CompositionLocalProvider(
        LocalMbShell provides MbShell(tabs = { PlaceTabs(placeTabs(access, page), page, MenuCounts()) {} }), content = content,
    )

    private fun group(id: String, label: String) = GroupSummary(id, "p-1", "العربية", "t-1", "الفصل الأول", label, 20, 12, archived = false)

    /** 003: the teacher's classes are asked for when the page opens. */
    @Test fun aTeachersGroupsLoad() {
        val api = FakeSchedulingApi().apply { groups += listOf(group("1", "الفجر"), group("2", "النور"), group("3", "الإتقان")) }
        show { GroupsListScreen(GroupsViewModel(api), teacherMode = true, onOpenGroup = {}, print = { _, _ -> ByteArray(0) }) }
        for (name in listOf("الفجر", "النور", "الإتقان")) rule.onNodeWithText(name).assertIsDisplayed()
    }

    @Test fun aTeachersGroupsOfferRetryAndNeverSayNoneAfterAFailure() {
        val api = FakeSchedulingApi().apply { groups += group("1", "الفجر"); nextProblemOnce = TransportFailure.Offline.problem() }
        show { GroupsListScreen(GroupsViewModel(api), teacherMode = true, onOpenGroup = {}, print = { _, _ -> ByteArray(0) }) }
        rule.onAllNodesWithText(context.getString(R.string.groups_teacher_empty)).assertCountEquals(0)
        text(R.string.sync_retry).performClick()
        rule.onNodeWithText("الفجر").assertIsDisplayed()
    }

    /** 051 FR-014. */
    @Test fun aTeachersRegistersKeepTheTabsOfTheirEntry() {
        val api = FakeAttendanceApi()
        show {
            Tabbed(SchoolAccess("teacher", emptyList()), SchoolPage.Registers) {
                MyRegistersScreen(RegisterViewModel(api), api, { java.time.LocalDateTime.of(2026, 12, 14, 9, 0) }, {})
            }
        }
        for (tab in listOf(R.string.nav_week, R.string.nav_registers, R.string.absence_my_title, R.string.register_my_title)) text(tab).assertIsDisplayed()
    }

    /** 051 FR-014: «اليوم» is titled and its tabs are there; «المتابعة الورقية» (061) has its own entry. */
    @Test fun theOfficesTodayKeepsTheTabsOfItsEntry() {
        val access = SchoolAccess("director", emptyList())
        val api = object : FakeAttendanceApi() {
            override suspend fun page(path: String, query: List<Pair<String, String>>) = JSONObject("""{"items":[],"total":0}""")
        }
        show {
            Tabbed(access, SchoolPage.Today) {
                SchedulingDestination(
                    FakeSchedulingApi(), FakeStudentsApi(), "m", SchoolRoute(SchoolPage.Today), access, today, false, {}, {}, attendance = api,
                )
            }
        }
        text(R.string.place_today).assertIsDisplayed()
        val tabs = placeTabs(access, SchoolPage.Today)
        assertEquals(5, tabs.size)
        tabs.forEach { rule.onNodeWithText(context.getString(it.label)).assertExists() }
    }

    /** 051 FR-006. */
    @Test fun aGuardianFindsTheAccountOnTheHome() {
        var opened = 0
        show {
            FamilyHomeContent(
                data = FamilyHomeData(
                    schoolName = "مدرسة النور النموذجية", personName = "لينا عمراني", formOfAddress = "f", role = "guardian",
                    children = emptyList(), selectedChildId = null, childName = "", today = today, now = LocalTime.NOON,
                    weekDays = schoolWeek(today, listOf(5, 6)), entries = emptyList(), notice = null, nextSessions = emptyList(),
                    schoolPhone = null, language = "ar", monthNames = "maghreb",
                ),
                onSelectChild = {}, onOpenAttendance = {}, onOpenMessages = {}, onOpenAccount = { opened++ }, onCall = null, onSearch = {},
            )
        }
        rule.onNodeWithContentDescription(context.getString(R.string.nav_account)).performClick()
        assertEquals(1, opened)
        // 005 FR-017: whoever the school does not let write is not shown the action.
        rule.onNodeWithText(context.getString(R.string.family_action_message)).assertDoesNotExist()
    }

    /** 012 FR-023, 005 FR-033: only an urgent request is above the child's day; an answered invitation is one line. */
    @Test fun aGuardiansHomeOpensOnTheChildsDay() {
        fun item(id: String, type: String, urgent: Boolean = false) = ChildItem(
            noticeId = id, studentId = "c1", itemType = type, urgent = urgent, state = ChildItem.State.OPEN, title = id,
            sentAt = "2026-12-20T08:00:00Z", closedAt = null, acknowledgementRequested = false, acknowledged = false,
        )
        fun invitation(id: String, answer: String?) = FamilyActivity(
            id, "c1", "إلياس", id, id, "المتحف", "2026-12-22", "09:00", "12:00", null, null, true, null, answer, null, canAnswer = true,
        )
        val activities = java.lang.reflect.Proxy.newProxyInstance(javaClass.classLoader, arrayOf(ActivitiesApi::class.java)) { proxy, method, args ->
            when (method.name) {
                "equals" -> proxy === args[0]
                "invitations" -> listOf(invitation("ANSWERED", "agree"), invitation("ASKS", null))
                else -> emptyList<Any>()
            }
        } as ActivitiesApi
        var mayAsk by androidx.compose.runtime.mutableStateOf(true)
        show {
            FamilyHomeContent(
                data = FamilyHomeData(
                    schoolName = "مدرسة النور النموذجية", personName = "لينا عمراني", formOfAddress = "f", role = "guardian",
                    children = listOf(com.manbitna.api.ChildSummary("c1", "إلياس")), selectedChildId = "c1", childName = "DAY", today = today, now = LocalTime.NOON,
                    weekDays = schoolWeek(today, listOf(5, 6)), entries = emptyList(), notice = null, nextSessions = emptyList(),
                    schoolPhone = null, language = "ar", monthNames = "maghreb",
                ),
                onSelectChild = {}, onOpenAttendance = {}, onOpenMessages = {}, onOpenAccount = {}, onCall = null, onSearch = {},
                childItems = listOf(item("URGENT", "presence_request", urgent = true), item("NOTE", "behaviour_note")), activities = activities, mayAsk = mayAsk, onMessageSchool = {},
            )
        }
        rule.waitForIdle()
        val tops = listOf("URGENT", "DAY", context.getString(R.string.family_action_message), "ASKS", "NOTE", "ANSWERED").map {
            (if (it == "DAY") rule.onNodeWithContentDescription(it) else rule.onNodeWithText(it)).getUnclippedBoundsInRoot().top
        }
        assertEquals(tops.sorted(), tops)
        rule.onAllNodesWithText(context.getString(R.string.activities_family_agree)).assertCountEquals(1)
        // Writing is not offered where the school takes no question.
        mayAsk = false
        rule.waitForIdle()
        rule.onAllNodesWithText(context.getString(R.string.family_action_message)).assertCountEquals(0)
    }

    /** 028 FR-010. */
    @Test fun aRefusedCameraOffersTheSettingsAndTheDaysRegisters() {
        val asked = mutableListOf<String>()
        show {
            ScanContent(
                true, null, CheckInState.Ready, emptyList(), 0, CameraProblem.Denied, twoCameras = true, onBack = {}, onSwitchCamera = {},
                onRetryCamera = {}, onOpenSettings = { asked += "settings" }, onManual = { asked += "registers" },
                onChoose = {}, onDismiss = {}, onReconcile = {}, camera = {},
            )
        }
        for (gone in listOf(R.string.scan_next_ready, R.string.scan_frame_hint, R.string.scan_retry)) {
            rule.onAllNodesWithText(context.getString(gone)).assertCountEquals(0)
        }
        text(R.string.scan_open_settings).performClick()
        text(R.string.scan_open_registers).performClick()
        assertEquals(listOf("settings", "registers"), asked)
    }

    /** 028 FR-039. */
    @Test fun aFailedListShowsNoCountsAndLoadsOnRetry() {
        var fail = true
        val source = object : QueueSource {
            override suspend fun page(path: String, query: List<Pair<String, String>>): JSONObject {
                if (fail) throw ProblemException(TransportFailure.Offline.problem())
                return JSONObject("""{"items":[],"total":0,"views":[{"key":"all","label":"","count":7}]}""")
            }
            override suspend fun print(path: String, body: JSONObject) = ByteArray(0)
            override suspend fun act(path: String, body: JSONObject) = Unit
        }
        show {
            QueueScreen(source, "/today", listOf("all" to "الكل"), emptyList(), null, "لا شيء", "اليوم", row = { _, _, _ -> MbDataRow("1", "") })
        }
        rule.onAllNodesWithText("0", substring = true).assertCountEquals(0)
        fail = false
        text(R.string.sync_retry).performClick()
        rule.onNodeWithText("7", substring = true).assertIsDisplayed()
    }

    @Test fun aPresenceRequestThatFailedToLoadLoadsOnRetry() {
        val api = FakePresenceApi().apply { fail = TransportFailure.Offline.problem() }
        show { Column { OfficeTrackingScreen(OfficeTrackingViewModel(api, "r1"), ZoneId.of("UTC"), {}) } }
        api.fail = null
        text(R.string.sync_retry).performClick()
        text(R.string.presence_app_recipients).assertExists()
    }
}
