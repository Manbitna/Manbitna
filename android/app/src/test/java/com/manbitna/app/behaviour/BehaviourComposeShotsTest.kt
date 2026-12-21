package com.manbitna.app.behaviour

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.ide.common.rendering.api.SessionParams
import com.android.resources.Density as ResourceDensity
import com.manbitna.app.api.BehaviourCompose
import com.manbitna.app.api.BehaviourKindChoice
import com.manbitna.app.api.BehaviourMotive
import com.manbitna.app.ui.components.MbAttendanceMark
import com.manbitna.app.ui.components.MbRegisterRow
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbStyle
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Rule
import org.junit.Test

/** Device sizes for 040's shots: a 390 dp phone, the same at 200 % text, and the smallest phone (320 dp). Arabic, RTL. */
internal object BehaviourShots {
    val phone = DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false)
    val large = phone.copy(fontScale = 2.0f)
    val smallest = phone.copy(screenWidth = 640, screenHeight = 1400, density = ResourceDensity.XHIGH, xdpi = 320, ydpi = 320)
    /** The spec's worst case: 200 % text on the smallest phone. */
    val smallestLarge = smallest.copy(fontScale = 2.0f)

    fun Paparazzi.shot(name: String, config: DeviceConfig, content: @Composable () -> Unit) {
        unsafeUpdateConfig(config)
        snapshot(name = name) {
            MbTheme(paletteId = "sidr", style = MbStyle.Waha, appearance = MbAppearance.Light, reducedMotion = true) {
                Column(Modifier.fillMaxWidth().background(LocalMbColors.current.bg)) { content() }
            }
        }
    }
}

/** Fictional compose payload for a girl, worded as the school sends it. */
internal fun salmaCompose() = BehaviourCompose(
    "سلمى ناصر", 2,
    listOf(
        BehaviourKindChoice(
            "praise", "إشادة",
            listOf(
                BehaviourMotive("praise.helped_classmate", "ساعدت زميلتها", false),
                BehaviourMotive("praise.participated", "شاركت بفاعلية", false),
                BehaviourMotive("praise.memorised", "أتقنت الحفظ", false),
                BehaviourMotive("praise.other", "أخرى", true),
            ),
        ),
        BehaviourKindChoice("concern", "تنبيه", listOf(BehaviourMotive("concern.talking", "الكلام أثناء الدرس", false), BehaviourMotive("concern.other", "أخرى", true))),
        BehaviourKindChoice("incident", "حادثة", listOf(BehaviourMotive("incident.damaged_items", "إتلاف أدوات", false), BehaviourMotive("incident.other", "أخرى", true))),
    ),
)

/** 040 T025: the register row with its «ملاحظة» button and the compose sheet's two steps. */
class BehaviourComposeShotsTest {
    @get:Rule
    val paparazzi = Paparazzi(
        deviceConfig = BehaviourShots.phone,
        renderingMode = SessionParams.RenderingMode.SHRINK,
        maxPercentDifference = 1.5,
    )

    @Composable
    private fun Rows() {
        MbRegisterRow("سلمى ناصر", MbAttendanceMark.Present, {}, Modifier.padding(horizontal = 16.dp), onNote = {}, noteCount = 1)
        MbRegisterRow("عبد الرحمن بن عبد الله القسنطيني", null, {}, Modifier.padding(horizontal = 16.dp), onNote = {})
        MbRegisterRow("آدم منصور", MbAttendanceMark.Late, {}, Modifier.padding(horizontal = 16.dp), showDivider = false)
    }

    private fun state(step: Int) = BehaviourComposeState(listOf(ComposePupil("s1", "سلمى ناصر")), "g1", "lesson-1").apply {
        composes = mapOf("s1" to salmaCompose())
        pickKind("praise")
        toggle("praise.participated")
        toggle("praise.other")
        text = "مشاركة متميّزة في حلقة اليوم."
        this.step = step
        if (step == 2) audience = "both"
    }

    @Test fun rowPhone() = with(BehaviourShots) { paparazzi.shot("register_row_note_390_ar", phone) { Rows() } }
    @Test fun rowLargeText() = with(BehaviourShots) { paparazzi.shot("register_row_note_200pct_ar", large) { Rows() } }
    @Test fun rowSmallest() = with(BehaviourShots) { paparazzi.shot("register_row_note_320_ar", smallest) { Rows() } }
    @Test fun rowSmallestLarge() = with(BehaviourShots) { paparazzi.shot("register_row_note_320_200pct_ar", smallestLarge) { Rows() } }
    @Test fun composeSmallestLarge() = with(BehaviourShots) { paparazzi.shot("compose_step1_320_200pct_ar", smallestLarge) { ComposeSheetContent(state(1), {}) } }

    @Test fun composeKind() = with(BehaviourShots) { paparazzi.shot("compose_step1_390_ar", phone) { ComposeSheetContent(state(1), {}) } }
    @Test fun composeKindLarge() = with(BehaviourShots) { paparazzi.shot("compose_step1_200pct_ar", large) { ComposeSheetContent(state(1), {}) } }
    @Test fun composeAudience() = with(BehaviourShots) { paparazzi.shot("compose_step2_390_ar", phone) { ComposeSheetContent(state(2), {}) } }
    @Test fun composeAudienceSmallest() = with(BehaviourShots) { paparazzi.shot("compose_step2_320_ar", smallest) { ComposeSheetContent(state(2), {}) } }

    @Test fun composeSeveralPupils() = with(BehaviourShots) {
        paparazzi.shot("compose_multi_390_ar", phone) {
            val s = BehaviourComposeState(listOf(ComposePupil("s1", "سلمى ناصر"), ComposePupil("s2", "آدم منصور")), "g1").apply {
                composes = mapOf("s1" to salmaCompose(), "s2" to salmaCompose().copy(studentName = "آدم منصور", guardianRecipients = 0))
                pickKind("praise")
                toggle("praise.participated")
                step = 2
                audience = "guardians"
                previewIndex = 1
            }
            ComposeSheetContent(s, {})
        }
    }
}
