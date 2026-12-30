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
    /** The person «مراسلة» opens, the number and the reminder's text: absent when the viewer may not have them. */
    val payerPersonId: String? = null,
    val payerPhone: String? = null,
    val reminder: String? = null,
)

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
    /** What a reversal cancels: a payment, or a refund. */
    val reversesId: String? = null,
)

/** The amount as the ledger counts it (006 FR-010): money out is negative, and so is a cancelled payment. */
fun TuitionPayment.signed(all: List<TuitionPayment>): Long = when (kind) {
    "refund" -> -amount
    "reversal" -> if (all.any { it.id == reversesId && it.kind == "refund" }) amount else -amount
    else -> amount
}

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
    /** One per form (006 FR-018): sent again after a lost answer, the school records the payment once. */
    val requestId: String,
)

/** What a pupil's payers owe for them (006 FR-019). */
data class StudentBalance(val outstanding: Long, val overdue: Long, val payers: List<PayerBalance>)

data class PayerBalance(val payerId: String, val payerName: String, val outstanding: Long, val overdue: Long)

/** The tuition endpoints the phone uses (006): payer account, desk payment, guardian statement. */
interface TuitionApi {
    suspend fun payer(payerId: String): PayerAccount
    suspend fun recordPayment(payment: NewPayment): TuitionPayment
    /** Uses what is left of a payment on open charges. */
    suspend fun allocate(paymentId: String, allocations: List<PaymentAllocation>): TuitionPayment = throw UnsupportedOperationException()
    suspend fun student(studentId: String): StudentBalance = throw UnsupportedOperationException()
    suspend fun statement(): PayerAccount
    suspend fun charge(chargeId: String): ChargeDetail
    suspend fun reversePayment(paymentId: String, reason: String): TuitionPayment
    /** The PDF of a payer account, a charge or the statement (046): `path` is the list's print address. */
    suspend fun printList(path: String, body: JSONObject): ByteArray = throw UnsupportedOperationException()
}

class HttpTuitionApi(baseUrl: String, membershipId: String, token: String, language: () -> String? = { null }) : TuitionApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun payer(payerId: String): PayerAccount = parseAccount(http.get("/tuition/payers/$payerId"))

    override suspend fun recordPayment(payment: NewPayment): TuitionPayment =
        parsePayment(JSONObject(http.request("POST", "/tuition/payments", paymentBody(payment))))

    override suspend fun allocate(paymentId: String, allocations: List<PaymentAllocation>): TuitionPayment =
        parsePayment(JSONObject(http.request("POST", "/tuition/payments/$paymentId/allocations", wire(allocations))))

    override suspend fun student(studentId: String): StudentBalance = http.get("/tuition/students/$studentId").let { o ->
        StudentBalance(
            o.optLong("outstanding"), o.optLong("overdue"),
            o.list("payers").mapJson { PayerBalance(it.getString("payerId"), it.optString("payerName"), it.optLong("outstanding"), it.optLong("overdue")) },
        )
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

internal fun paymentBody(payment: NewPayment): JSONObject = JSONObject()
    .put("payerId", payment.payerId)
    .put("receivedOn", payment.receivedOn)
    .put("method", payment.method)
    .put("amount", payment.amount)
    .put("allocations", wire(payment.allocations))
    .put("requestId", payment.requestId)
    .apply { payment.reference?.let { put("reference", it) } }

private fun wire(allocations: List<PaymentAllocation>) =
    JSONArray(allocations.map { JSONObject().put("chargeId", it.chargeId).put("amount", it.amount) })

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
    payerPersonId = o.str("payerPersonId"),
    payerPhone = o.str("payerPhone"),
    reminder = o.str("reminder"),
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
    reversesId = o.str("reversesId"),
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
