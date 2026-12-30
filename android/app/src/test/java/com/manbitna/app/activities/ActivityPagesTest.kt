package com.manbitna.app.activities

import android.content.Context
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ApplicationProvider
import com.manbitna.app.R
import com.manbitna.app.api.ActivitiesApi
import com.manbitna.app.api.ActivityInput
import com.manbitna.app.api.ActivityOptions
import com.manbitna.app.api.ActivitySummary
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.home.DataPage
import com.manbitna.app.api.FamilyActivity
import com.manbitna.app.api.ProblemException
import com.manbitna.app.home.ActivitiesScreen
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.lang.reflect.Proxy
import java.time.LocalDate

/** Issue 172: the activity form keeps what was typed, and an answered invitation no longer asks (047 FR-032). Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h2000dp-xxhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ActivityPagesTest {
    @get:Rule val rule = createComposeRule()

    private val context = ApplicationProvider.getApplicationContext<Context>()
    private fun word(@StringRes id: Int, vararg args: Any) = context.getString(id, *args)
    private fun show(content: @Composable () -> Unit) = rule.setContent { MbTheme(reducedMotion = true) { content() } }
    private fun count(text: String) = rule.onAllNodesWithText(text).fetchSemanticsNodes().size

    private val unused = Proxy.newProxyInstance(ActivitiesApi::class.java.classLoader, arrayOf(ActivitiesApi::class.java)) { self, m, args ->
        when (m.name) {
            "equals" -> self === args[0]
            "hashCode" -> System.identityHashCode(self)
            else -> error("unused: ${m.name}")
        }
    } as ActivitiesApi

    /** A school that refuses every activity for its name and its place. */
    private val refusing = object : ActivitiesApi by unused {
        override suspend fun browse(query: Map<String, String>, cursor: String?) = DataPage<ActivitySummary>(emptyList(), null, emptyList(), 0)
        override suspend fun options() = ActivityOptions(emptyList(), emptyList(), emptyList())
        override suspend fun create(input: ActivityInput) =
            throw ProblemException(ApiProblem(422, "validation_failed", "", errors = mapOf("name" to "اكتب اسم النشاط", "place" to "اكتب المكان")))
    }

    private fun openForm() {
        show { ActivitiesScreen(refusing, canPhones = false, today = LocalDate.of(2026, 12, 29), monthNames = null, onBack = {}) }
        rule.onNodeWithContentDescription(word(R.string.activities_new)).performClick()
        rule.waitForIdle()
    }

    private fun typeName(text: String) = rule.onAllNodes(hasSetTextAction())[0].performTextInput(text)

    @Test fun editingAFieldRemovesItsErrorAndTheLastOneRemovesTheBanner() {
        openForm()
        rule.onNodeWithText(word(R.string.activities_publish)).performScrollTo().performClick()
        rule.waitForIdle()
        assertEquals(1, count("اكتب اسم النشاط"))
        assertEquals(1, count(word(R.string.activities_error_check)))
        typeName("زيارة")
        rule.waitForIdle()
        assertEquals("the field was answered", 0, count("اكتب اسم النشاط"))
        assertEquals("the other one still waits", 1, count("اكتب المكان"))
        rule.onAllNodes(hasSetTextAction())[1].performTextInput("المتحف")
        rule.waitForIdle()
        assertEquals(0, count(word(R.string.activities_error_check)))
    }

    @Test fun leavingAFormWithChangesAsksFirst() {
        openForm()
        typeName("زيارة المتحف")
        rule.waitForIdle()
        rule.onNodeWithContentDescription(word(R.string.action_back)).performClick()
        rule.onNodeWithText(word(R.string.activities_leave_title)).assertExists()
        rule.onNodeWithText(word(R.string.activities_leave_keep)).performClick()
        rule.waitForIdle()
        rule.onNodeWithText("زيارة المتحف").assertExists()
        rule.onNodeWithContentDescription(word(R.string.action_back)).performClick()
        rule.onNodeWithText(word(R.string.activities_leave_discard)).performClick()
        rule.waitForIdle()
        rule.onAllNodesWithText("زيارة المتحف").assertCountEquals(0)
    }

    @Test fun anUntouchedFormClosesAtOnce() {
        openForm()
        rule.onNodeWithContentDescription(word(R.string.action_back)).performClick()
        rule.waitForIdle()
        rule.onAllNodesWithText(word(R.string.activities_leave_title)).assertCountEquals(0)
        rule.onAllNodesWithText(word(R.string.activities_publish)).assertCountEquals(0)
    }

    private fun invitation(answer: String?) = FamilyActivity(
        "n1", "s1", "إلياس عمراني", "دعوة: زيارة المتحف", "زيارة المتحف", "المتحف", "2027-01-05", "09:00", "12:00", null, null,
        consentRequired = true, replyBy = "2027-01-03", answer = answer, note = "يحتاج وجبة خفيفة", canAnswer = true,
    )

    @Test fun anAnsweredInvitationShowsTheAnswerAndOneActionToChangeIt() {
        show { FamilyActivityPage(unused, invitation("agree"), null, Modifier, {}, {}) }
        val question = word(R.string.activities_family_question, "إلياس عمراني")
        assertEquals(1, count(word(R.string.activities_family_agreed)))
        assertEquals("the saved note", 1, count("يحتاج وجبة خفيفة"))
        assertEquals("the question is not asked again", 0, count(question))
        assertEquals(0, count(word(R.string.activities_family_agree)))
        rule.onNodeWithText(word(R.string.activities_family_change)).performClick()
        rule.waitForIdle()
        assertEquals(1, count(question))
        assertEquals("prefilled", 1, count("يحتاج وجبة خفيفة"))
    }

    @Test fun anUnansweredInvitationAsks() {
        show { FamilyActivityPage(unused, invitation(null), null, Modifier, {}, {}) }
        assertEquals(1, count(word(R.string.activities_family_question, "إلياس عمراني")))
        assertEquals(0, count(word(R.string.activities_family_change)))
    }
}
