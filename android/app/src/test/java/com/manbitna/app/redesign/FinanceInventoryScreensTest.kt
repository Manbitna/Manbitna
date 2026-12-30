package com.manbitna.app.redesign

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.ide.common.rendering.api.SessionParams
import com.manbitna.app.api.ChargeDetail
import com.manbitna.app.api.InventoryItem
import com.manbitna.app.api.InventoryOptions
import com.manbitna.app.api.InventoryRoom
import com.manbitna.app.api.NewPayment
import com.manbitna.app.api.PayerAccount
import com.manbitna.app.api.TuitionApi
import com.manbitna.app.api.TuitionCharge
import com.manbitna.app.api.TuitionPayment
import com.manbitna.app.home.AccountView
import com.manbitna.app.api.ChargeAdjustment
import com.manbitna.app.api.ChargeAllocation
import com.manbitna.app.api.InventoryApi
import com.manbitna.app.api.InventoryChange
import com.manbitna.app.api.InventoryDetail
import com.manbitna.app.api.InventoryFields
import com.manbitna.app.api.InventoryHistory
import com.manbitna.app.home.DataPage
import com.manbitna.app.home.ChargeView
import com.manbitna.app.home.InventoryForm
import com.manbitna.app.home.InventoryItemBody
import com.manbitna.app.home.ReversePaymentForm
import com.manbitna.app.home.StudentBalanceCard
import com.manbitna.app.api.PayerBalance
import com.manbitna.app.api.StudentBalance
import com.manbitna.app.home.PaymentForm
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbStyle
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Rule
import org.junit.Test
import java.time.LocalDate

/** 022 finance and inventory screens in Waha with the السدر palette, light and dark. Fictional data only. */
class FinanceInventoryScreensTest {
    @get:Rule
    val paparazzi = Paparazzi(
        deviceConfig = DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false, screenHeight = 2600),
        renderingMode = SessionParams.RenderingMode.NORMAL,
        maxPercentDifference = 1.5,
    )

    private val noApi = object : TuitionApi {
        override suspend fun payer(payerId: String): PayerAccount = error("not used")
        override suspend fun recordPayment(payment: NewPayment): TuitionPayment = error("not used")
        override suspend fun statement(): PayerAccount = error("not used")
        override suspend fun charge(chargeId: String): ChargeDetail = error("not used")
        override suspend fun reversePayment(paymentId: String, reason: String): TuitionPayment = error("not used")
    }

    private fun charge(id: String, name: String, month: String, adjusted: Long, paid: Long, status: String, overdue: Long = 0) = TuitionCharge(
        id, name, "A1", "p1", "ليلى عمراني", "رسوم $month", month, adjusted, paid, adjusted - paid, overdue, "2026-12-05", status,
    )

    private val account = PayerAccount(
        "p1", "ليلى عمراني", 4_800_000, 3_200_000, 1_600_000, 800_000, 0,
        charges = listOf(
            charge("c1", "إلياس عمراني", "2026-10", 800_000, 800_000, "paid"),
            charge("c2", "سعاد عمراني", "2026-11", 800_000, 0, "overdue", overdue = 800_000),
            charge("c3", "إلياس عمراني", "2026-12", 800_000, 0, "open"),
        ),
        payments = listOf(
            TuitionPayment("r1", "reversal", "2026-11-04", "cash", null, 1_600_000, 0, false, reversesId = "m1"),
            TuitionPayment("m1", "payment", "2026-11-03", "cash", null, 1_600_000, 0, true),
        ),
    )

    private val options = InventoryOptions(
        4, listOf("كرسي", "طاولة"),
        listOf(InventoryRoom("r1", "قاعة 1", null), InventoryRoom("r2", "المكتبة", "الفرع الشمالي")),
    )

    private fun snap(name: String, appearance: MbAppearance, content: @Composable () -> Unit) {
        paparazzi.snapshot(name = name) {
            MbTheme(paletteId = "sidr", style = MbStyle.Waha, appearance = appearance, reducedMotion = true) {
                Box(Modifier.background(LocalMbColors.current.bg)) { content() }
            }
        }
    }

    @Test fun accountLight() = snap("tuition_account_sidr_waha_light", MbAppearance.Light) { AccountView(account, "DZD", {}, {}, {}) }
    @Test fun accountDark() = snap("tuition_account_sidr_waha_dark", MbAppearance.Dark) { AccountView(account, "DZD", {}, {}, {}) }
    @Test fun statementLight() = snap("tuition_statement_sidr_waha_light", MbAppearance.Light) { AccountView(account, "DZD", null, null, null, statement = true) }
    @Test fun studentBalanceLight() = snap("tuition_student_balance_sidr_waha_light", MbAppearance.Light) {
        StudentBalanceCard(StudentBalance(1_600_000, 800_000, listOf(PayerBalance("p1", "ليلى عمراني", 1_600_000, 800_000))), "DZD", {}, {})
    }
    @Test fun paymentFormFilledLight() = snap("tuition_payment_form_filled_sidr_waha_light", MbAppearance.Light) {
        PaymentForm(noApi, account, "DZD", LocalDate.of(2026, 12, 12), {}, Modifier, "10000")
    }
    @Test fun paymentFormLight() = snap("tuition_payment_form_sidr_waha_light", MbAppearance.Light) {
        PaymentForm(noApi, account, "DZD", LocalDate.of(2026, 12, 12), {}, Modifier)
    }
    @Test fun inventoryAddLight() = snap("inventory_add_sidr_waha_light", MbAppearance.Light) { InventoryForm(options, null, { }, {}) }
    @Test fun inventoryEditDark() = snap("inventory_edit_sidr_waha_dark", MbAppearance.Dark) {
        InventoryForm(options, InventoryItem("i1", 3, "كرسي", "r1", "قاعة 1", "repair", "ساق مكسورة", false), { }, {})
    }

    private val chair = InventoryItem("i1", 3, "كرسي", "r1", "قاعة 1", "repair", "ساق مكسورة", false)

    private val noInventory = object : InventoryApi {
        override suspend fun browse(query: Map<String, String>, cursor: String?) = DataPage<com.manbitna.app.api.InventoryItem>(emptyList())
        override suspend fun options(): InventoryOptions = error("not used")
        override suspend fun detail(id: String): InventoryDetail = error("not used")
        override suspend fun add(fields: InventoryFields): List<InventoryItem> = error("not used")
        override suspend fun update(id: String, fields: InventoryFields): InventoryItem = error("not used")
        override suspend fun retire(id: String, reason: String): InventoryItem = error("not used")
        override suspend fun restore(id: String, reason: String): InventoryItem = error("not used")
    }

    private val chargeDetail = ChargeDetail(
        charge = charge("c2", "سعاد عمراني", "2026-11", 700_000, 200_000, "overdue", overdue = 500_000),
        kind = "tuition", amount = 800_000,
        adjustments = listOf(ChargeAdjustment("discount", 100_000, "أخ ثانٍ", "2026-11-01")),
        allocations = listOf(ChargeAllocation("m1", 200_000, "2026-11-03")),
    )

    @Test fun inventoryItemLight() = snap("inventory_item_sidr_waha_light", MbAppearance.Light) {
        InventoryItemBody(
            noInventory, "i1",
            InventoryDetail(chair, listOf(InventoryHistory("2026-11-20T09:00:00Z", "نبيلة حداد", "update", "بعد الفحص", listOf(InventoryChange("condition", "good", "repair"))))),
            {}, {}, {},
        )
    }
    @Test fun chargeLight() = snap("tuition_charge_sidr_waha_light", MbAppearance.Light) { ChargeView(chargeDetail, "DZD") }
    @Test fun chargeDark() = snap("tuition_charge_sidr_waha_dark", MbAppearance.Dark) { ChargeView(chargeDetail, "DZD") }
    @Test fun reversalLight() = snap("tuition_reversal_sidr_waha_light", MbAppearance.Light) { ReversePaymentForm(noApi, "ليلى عمراني", account.payments.first(), "DZD", {}) }
    @Test fun reversalDark() = snap("tuition_reversal_sidr_waha_dark", MbAppearance.Dark) { ReversePaymentForm(noApi, "ليلى عمراني", account.payments.first(), "DZD", {}) }
}
