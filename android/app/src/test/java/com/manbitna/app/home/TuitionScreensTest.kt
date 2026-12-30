package com.manbitna.app.home

import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.ChargeDetail
import com.manbitna.app.api.NewPayment
import com.manbitna.app.api.PayerAccount
import com.manbitna.app.api.PaymentAllocation
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.TuitionApi
import com.manbitna.app.api.TuitionCharge
import com.manbitna.app.api.TuitionPayment
import com.manbitna.app.api.parseCharge
import com.manbitna.app.api.paymentBody
import com.manbitna.app.ui.theme.MbTheme
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import java.net.SocketTimeoutException
import java.time.LocalDate

/** The money pages of the desk and the guardian (006; issue 166). Fictional data only. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class TuitionScreensTest {
    @get:Rule val rule = createComposeRule()

    private fun text(id: Int) = RuntimeEnvironment.getApplication().getString(id)

    /** A school that records each request id once (006 FR-018) and whose first answer never arrives. */
    private class School(private val onSecond: () -> Unit = {}) : TuitionApi {
        val sent = mutableListOf<NewPayment>()
        val recorded = linkedMapOf<String, NewPayment>()

        override suspend fun recordPayment(payment: NewPayment): TuitionPayment {
            sent += payment
            if (sent.size > 1) onSecond()
            recorded.putIfAbsent(payment.requestId, payment)
            if (sent.size == 1) throw SocketTimeoutException()
            return TuitionPayment(payment.requestId, "payment", payment.receivedOn, payment.method, null, payment.amount, 0, false)
        }

        override suspend fun payer(payerId: String): PayerAccount = error("not used")
        override suspend fun statement(): PayerAccount = error("not used")
        override suspend fun charge(chargeId: String): ChargeDetail = error("not used")
        override suspend fun reversePayment(paymentId: String, reason: String): TuitionPayment = error("not used")
    }

    private val account = PayerAccount(
        "p1", "ليلى عمراني", 800_000, 0, 800_000, 800_000, 0,
        charges = listOf(TuitionCharge("c1", "سعاد عمراني", "A1", "p1", "ليلى عمراني", "رسوم نوفمبر", "2026-11-01", 800_000, 0, 800_000, 800_000, "2026-11-05", "overdue")),
        payments = listOf(TuitionPayment("m1", "payment", "2026-11-03", "cash", null, 100_000, 0, true)),
    )

    private fun form(school: TuitionApi, onUnanswered: () -> Unit = {}, onDone: () -> Unit = {}) = rule.setContent {
        MbTheme(paletteId = "sidr") { PaymentForm(school, account, "DZD", LocalDate.of(2026, 12, 12), onDone, Modifier, null, onUnanswered) }
    }

    private fun press(label: String) {
        rule.onNode(hasScrollToNodeAction()).performScrollToNode(hasText(label))
        rule.onNodeWithText(label).performClick()
        rule.waitForIdle()
    }

    @Test fun `a retry after a timeout records one payment`() {
        val school = School()
        var done = 0
        var lost = 0
        form(school, { lost++ }) { done++ }
        press(text(R.string.tuition_pay_all))
        press(text(R.string.tuition_record_payment))
        assertEquals("the lost answer keeps the form", 0, done)
        assertEquals("and the account below is read again", 1, lost)
        press(text(R.string.tuition_record_payment))
        assertEquals(2, school.sent.size)
        assertEquals("the second try is the same request", school.sent[0], school.sent[1])
        assertEquals(1, school.recorded.size)
        assertEquals(1, done)
        assertEquals(800_000L, school.sent[0].amount)
        assertEquals(listOf(PaymentAllocation("c1", 800_000)), school.sent[0].allocations)
        assertEquals(school.sent[0].requestId, paymentBody(school.sent[0]).getString("requestId"))
    }

    @Test fun `a refused retry after a lost answer says the payment is already there`() {
        form(School { throw ProblemException(ApiProblem(422, "validation_failed", "بيانات غير صالحة")) })
        press(text(R.string.tuition_pay_all))
        press(text(R.string.tuition_record_payment))
        press(text(R.string.tuition_record_payment))
        rule.onNode(hasScrollToNodeAction()).performScrollToNode(hasText(text(R.string.tuition_payment_repeated)))
    }

    @Test fun `the reversal names the payment it cancels`() {
        rule.setContent { MbTheme(paletteId = "sidr") { ReversePaymentForm(School(), "ليلى عمراني", account.payments.first(), "DZD", {}) } }
        rule.onNodeWithText("ليلى عمراني").assertExists()
        rule.onNodeWithText(text(R.string.tuition_method_cash), substring = true).assertExists()
        rule.onNodeWithText("1\u202F000.00", substring = true).assertExists()
    }

    @Test fun `the unpaid view of the statement lists no payment`() {
        rule.setContent { MbTheme(paletteId = "sidr") { AccountView(account, "DZD", null, null, null, statement = true) } }
        rule.onAllNodesWithText(text(R.string.tuition_payments)).assertCountEquals(0)
        rule.onNodeWithText(text(R.string.dv_all), substring = true).performSemanticsAction(SemanticsActions.OnClick)
        rule.waitForIdle()
        rule.onNode(hasScrollToNodeAction()).performScrollToNode(hasText(text(R.string.tuition_payments)))
    }

    @Test fun `contact fields the viewer may not have stay absent`() {
        val row = parseCharge(JSONObject("""{"id":"c1","outstanding":1}"""))
        assertNull(row.payerPhone)
        assertNull(row.payerPersonId)
        assertNull(row.reminder)
    }
}
