package com.manbitna.app.api

import org.json.JSONArray
import org.json.JSONObject

/** One charge as the follow-up list and a payer's account show it (006 `ChargeRow`). Amounts are minor units. */
data class TuitionCharge(
    val id: String,
    val studentName: String,
    val groupName: String?,
    val payerId: String?,
    val payerName: String?,
    val description: String,
    val periodMonth: String?,
    val adjustedAmount: Long,
    val paidAmount: Long,
    val outstanding: Long,
    val overdueAmount: Long,
    val nextDueOn: String?,
    val status: String,
    val studentId: String = "",
)

data class TuitionSummary(val outstanding: Long, val overdue: Long, val collectedThisMonth: Long, val overdueCharges: Int, val overduePayers: Int)

data class ChargePage(val items: List<TuitionCharge>, val nextCursor: String?)

data class PaymentAllocation(val chargeId: String, val amount: Long)

data class TuitionPayment(
    val id: String,
    val kind: String,
    val receivedOn: String,
    val method: String,
    val reference: String?,
    val amount: Long,
    val unapplied: Long,
    val reversed: Boolean,
)

/** A payer's account: the totals, then their charges and payments (006 `Account`). */
data class PayerAccount(
    val payerId: String,
    val payerName: String,
    val charged: Long,
    val paid: Long,
    val outstanding: Long,
    val overdue: Long,
    val credit: Long,
    val charges: List<TuitionCharge>,
    val payments: List<TuitionPayment>,
)

data class ChargeAdjustment(val kind: String, val amount: Long, val reason: String?, val createdAt: String)

data class ChargeAllocation(val paymentId: String, val amount: Long, val receivedOn: String)

/** One charge with its adjustments and the payments applied to it (006 `Charge`). */
data class ChargeDetail(
    val charge: TuitionCharge,
    val kind: String,
    val amount: Long,
    val adjustments: List<ChargeAdjustment>,
    val allocations: List<ChargeAllocation>,
)

data class NewPayment(
    val payerId: String,
    val receivedOn: String,
    val method: String,
    val reference: String?,
    val amount: Long,
    val allocations: List<PaymentAllocation>,
)

/** The tuition endpoints the phone uses (006): follow-up, payer account, desk payment, guardian statement. */
interface TuitionApi {
    suspend fun summary(): TuitionSummary
    suspend fun charges(status: String?, q: String?, cursor: String?): ChargePage
    suspend fun payer(payerId: String): PayerAccount
    suspend fun recordPayment(payment: NewPayment): TuitionPayment
    suspend fun statement(): PayerAccount
    suspend fun charge(chargeId: String): ChargeDetail
    suspend fun reversePayment(paymentId: String, reason: String): TuitionPayment
    /** The PDF of a payer account, a charge or the statement (046): `path` is the list's print address. */
    suspend fun printList(path: String, body: JSONObject): ByteArray = throw UnsupportedOperationException()
}

class HttpTuitionApi(baseUrl: String, membershipId: String, token: String, language: () -> String? = { null }) : TuitionApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun summary(): TuitionSummary = http.get("/tuition/summary").let {
        TuitionSummary(it.optLong("outstanding"), it.optLong("overdue"), it.optLong("collectedThisMonth"), it.optInt("overdueCharges"), it.optInt("overduePayers"))
    }

    override suspend fun charges(status: String?, q: String?, cursor: String?): ChargePage =
        http.get("/tuition/charges", "status" to status, "q" to q, "cursor" to cursor).let {
            ChargePage(it.list("items").mapJson(::parseCharge), it.str("nextCursor"))
        }

    override suspend fun payer(payerId: String): PayerAccount = parseAccount(http.get("/tuition/payers/$payerId"))

    override suspend fun recordPayment(payment: NewPayment): TuitionPayment {
        val body = JSONObject()
            .put("payerId", payment.payerId)
            .put("receivedOn", payment.receivedOn)
            .put("method", payment.method)
            .put("amount", payment.amount)
            .put("allocations", JSONArray(payment.allocations.map { JSONObject().put("chargeId", it.chargeId).put("amount", it.amount) }))
        payment.reference?.let { body.put("reference", it) }
        return parsePayment(JSONObject(http.request("POST", "/tuition/payments", body)))
    }

    override suspend fun statement(): PayerAccount = parseAccount(http.get("/statement"))

    override suspend fun printList(path: String, body: JSONObject): ByteArray =
        http.request("POST", path, body, pdf = true).toByteArray(Charsets.ISO_8859_1)

    override suspend fun charge(chargeId: String): ChargeDetail = http.get("/tuition/charges/$chargeId").let { o ->
        ChargeDetail(
            charge = parseCharge(o),
            kind = o.optString("kind"),
            amount = o.optLong("amount"),
            adjustments = o.list("adjustments").mapJson { ChargeAdjustment(it.optString("kind"), it.optLong("amount"), it.str("reason"), it.optString("createdAt")) },
            allocations = o.list("allocations").mapJson { ChargeAllocation(it.optString("paymentId"), it.optLong("amount"), it.optString("receivedOn")) },
        )
    }

    override suspend fun reversePayment(paymentId: String, reason: String): TuitionPayment =
        parsePayment(JSONObject(http.request("POST", "/tuition/payments/$paymentId/reversal", JSONObject().put("reason", reason))))
}

internal fun parseCharge(o: JSONObject) = TuitionCharge(
    id = o.getString("id"),
    studentName = o.optString("studentName"),
    studentId = o.optString("studentId"),
    groupName = o.str("groupName"),
    payerId = o.str("payerId"),
    payerName = o.str("payerName"),
    description = o.optString("description"),
    periodMonth = o.str("periodMonth"),
    adjustedAmount = o.optLong("adjustedAmount"),
    paidAmount = o.optLong("paidAmount"),
    outstanding = o.optLong("outstanding"),
    overdueAmount = o.optLong("overdueAmount"),
    nextDueOn = o.str("nextDueOn"),
    status = o.optString("status"),
)

internal fun parsePayment(o: JSONObject) = TuitionPayment(
    id = o.getString("id"),
    kind = o.optString("kind"),
    receivedOn = o.optString("receivedOn"),
    method = o.optString("method"),
    reference = o.str("reference"),
    amount = o.optLong("amount"),
    unapplied = o.optLong("unapplied"),
    reversed = o.str("reversedById") != null,
)

internal fun parseAccount(o: JSONObject) = PayerAccount(
    payerId = o.getString("payerId"),
    payerName = o.optString("payerName"),
    charged = o.optLong("charged"),
    paid = o.optLong("paid"),
    outstanding = o.optLong("outstanding"),
    overdue = o.optLong("overdue"),
    credit = o.optLong("credit"),
    charges = o.list("charges").mapJson(::parseCharge),
    payments = o.list("payments").mapJson(::parsePayment),
)
