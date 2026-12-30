package com.manbitna.app.admin.grants

import android.app.Application
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import com.manbitna.api.Person
import com.manbitna.api.PersonMembership
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 057 FR-016: a grant is offered only for the people and the permissions it means something for. */
@RunWith(RobolectricTestRunner::class)
@Config(application = Application::class, sdk = [34], qualifiers = "en-w411dp-h891dp")
class GrantHoldersTest {
    @get:Rule val compose = createComposeRule()

    private fun person(name: String, role: String, permissions: List<String>, status: String = "active") =
        Person("p-$name", nameAr = name, memberships = listOf(PersonMembership("m-$name", role, status, applicablePermissions = permissions)))

    @Test fun onlyRolesInForceWithAPermissionAreOfferedByName() {
        val holders = grantHolders(
            listOf(
                person("ياسين", "teacher", listOf("contact_visibility")),
                person("بلال", "guardian", emptyList()),
                person("أمينة", "administrator", listOf("tuition", "contact_visibility")),
                person("سمير", "teacher", listOf("tuition"), status = "ended"),
            ),
        )
        assertEquals(listOf("m-أمينة", "m-ياسين"), holders.map { it.membershipId })
    }

    @Test fun changingThePersonKeepsAPermissionThatStillApplies() {
        var sent: Triple<String, String, String>? = null
        compose.setContent {
            CreateGrantSheet(
                listOf(
                    GrantHolder("m1", "Amina", "administrator", listOf("tuition", "contact_visibility")),
                    GrantHolder("m2", "Yacine", "teacher", listOf("contact_visibility")),
                ),
                onDismiss = {},
            ) { membership, permission, reason -> sent = Triple(membership, permission, reason) }
        }
        fun pick(label: String, option: String) {
            compose.onNodeWithContentDescription("$label:", substring = true).performSemanticsAction(SemanticsActions.OnClick)
            compose.waitForIdle()
            compose.onAllNodesWithText(option).onLast().performSemanticsAction(SemanticsActions.OnClick)
            compose.waitForIdle()
        }
        compose.onNodeWithText("Grant a permission").assertExists()
        pick("Holder", "Amina · Administrator")
        pick("Permission", "See phone numbers")
        pick("Holder", "Yacine · Teacher (male)")
        compose.onNodeWithContentDescription("Reason for", substring = true).performTextInput("calls")
        compose.onNodeWithText("Grant permission").assertIsEnabled().performSemanticsAction(SemanticsActions.OnClick)
        compose.waitForIdle()
        assertEquals(Triple("m2", "contact_visibility", "calls"), sent)
    }
}
