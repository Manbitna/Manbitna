package com.manbitna.app.redesign

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import com.manbitna.app.ui.theme.LocalMbColors
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.resources.Density as ResourceDensity
import com.manbitna.api.inbox.generated.models.DraftContent
import com.manbitna.api.inbox.generated.models.Flags
import com.manbitna.api.inbox.generated.models.Preview
import com.manbitna.api.inbox.generated.models.Selection
import com.manbitna.app.api.GroupSummary
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.TuitionSummary
import com.manbitna.app.groups.GroupsListContent
import com.manbitna.app.home.FeeSummary
import com.manbitna.app.inbox.NoticeForm
import com.manbitna.app.inbox.NoticeReview
import com.manbitna.app.inbox.RecipientPicker
import com.manbitna.app.inbox.isChosen
import com.manbitna.app.inbox.withMode
import com.manbitna.app.ui.foldedContains
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbStyle
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** 028 composer, recipient picker, review, groups and fee headline at 390 dp, Arabic, light. Fictional data. */
class OfficeMessagesScreensTest {
    @get:Rule
    val paparazzi = Paparazzi(
        deviceConfig = DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false),
        maxPercentDifference = 1.5,
    )

    private val phone = DeviceConfig.PIXEL_5.copy(
        locale = "ar", softButtons = false, screenWidth = 1170, screenHeight = 2000,
        density = ResourceDensity.XXHIGH, xdpi = 480, ydpi = 480,
    )

    private fun snap(name: String, content: @Composable () -> Unit) {
        paparazzi.unsafeUpdateConfig(phone)
        paparazzi.snapshot(name = name) {
            MbTheme(paletteId = "sidr", style = MbStyle.Waha, appearance = MbAppearance.Light, reducedMotion = true) {
                Column(Modifier.fillMaxSize().background(LocalMbColors.current.bg).padding(16.dp)) { content() }
            }
        }
    }

    private val groups = listOf("g1" to "تحفيظ القرآن للبنات", "g2" to "تحفيظ القرآن للبنين", "g3" to "تحفيظ القرآن للكبيرين")
    private fun content(selection: Selection) = DraftContent("اجتماع أولياء الأمور يوم الخميس.", selection, Flags(false, false, null))

    @Test fun form_empty() = snap("office_composer_390_ar_light") {
        NoticeForm(content(Selection(Selection.Mode.GROUPS)), true, false, false, false, {}, {}, {}, {})
    }

    @Test fun picker() = snap("office_recipients_390_ar_light") {
        RecipientPicker(Selection(Selection.Mode.GROUPS, groupIds = setOf("g2"), groupRecipients = Selection.GroupRecipients.BOTH), true, groups, emptyList(), {}, {})
    }

    @Test fun review() = snap("office_notice_review_390_ar_light") {
        NoticeReview(Preview("مدرسة الأمل", listOf("تحفيظ القرآن للبنين"), 42, 3, "a".repeat(64)), "اجتماع أولياء الأمور يوم الخميس.", Selection(Selection.Mode.GROUPS), true, {}, {})
    }

    @Test fun groups_and_fees() = snap("office_groups_fees_390_ar_light") {
        FeeSummary(TuitionSummary(250000, 120000, 250000, 2, 2), "DZD")
        GroupsListContent(
            listOf(
                GroupSummary("g1", "p", "تحفيظ", null, null, "تحفيظ القرآن للبنات", 12, 9, false, listOf(NamedRef("t1", "سلمى ناصر"))),
                GroupSummary("g2", "p", "تحفيظ", null, null, "تحفيظ القرآن للبنين", null, 14, false, listOf(NamedRef("t2", "خليل عادل"))),
            ), {},
        )
    }

    @Test fun no_default_audience_and_changed_category_starts_empty() {
        assertFalse(Selection(Selection.Mode.GROUPS).isChosen())
        assertFalse(Selection(Selection.Mode.SELECTED_STAFF).isChosen())
        assertTrue(Selection(Selection.Mode.ALL_GUARDIANS).isChosen())
        assertTrue(Selection(Selection.Mode.GROUPS, groupIds = setOf("g1"), groupRecipients = Selection.GroupRecipients.GUARDIANS).isChosen())
        assertFalse(Selection(Selection.Mode.GROUPS, groupIds = setOf("g1")).isChosen())
        val ticked = Selection(Selection.Mode.GROUPS, groupIds = setOf("g1"), groupRecipients = Selection.GroupRecipients.BOTH)
        assertEquals(Selection(Selection.Mode.ALL_STAFF), ticked.withMode(Selection.Mode.ALL_STAFF))
        assertEquals(ticked, ticked.withMode(Selection.Mode.GROUPS))
    }

    @Test fun one_normaliser_matches_arabic_variants() {
        assertTrue(foldedContains("أحمد الإدارة", "احمد"))
        assertTrue(foldedContains("المدرسة", ""))
        assertEquals(false, foldedContains("خليل", "سلمى"))
    }
}
