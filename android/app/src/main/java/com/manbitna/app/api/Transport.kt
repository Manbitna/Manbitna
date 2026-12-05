package com.manbitna.app.api

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.TimeoutCancellationException
import org.json.JSONException
import java.io.IOException
import java.io.InterruptedIOException

/**
 * A request that got no usable answer from the school (015 FR-030, FR-039): the phone is offline,
 * the request timed out, or what came back is not the API's JSON (a Wi-Fi sign-in page, a cut-off
 * body). The clients turn each one into an [ApiProblem] with status 0 and one of these codes, so
 * every screen that already handles [ProblemException] keeps working and none shows an exception
 * message. A server answer (401, 403, 5xx) is never one of these.
 */
enum class TransportFailure(val code: String) {
    Offline("network_unavailable"),
    Timeout("network_timeout"),
    Unrecognized("unrecognized_response");

    fun problem(): ApiProblem = ApiProblem(status = 0, code = code, title = "")

    companion object {
        fun ofCode(code: String?): TransportFailure? = entries.firstOrNull { it.code == code }
    }
}

/** The transport failure this problem stands for, or null for an answer from the server. */
val ApiProblem.transportFailure: TransportFailure?
    get() = if (status == 0) TransportFailure.ofCode(code) else null

/** Worth sending again unchanged: no answer, a timeout, rate limiting or a server-side failure (004 R3). */
val ApiProblem.isRetryable: Boolean
    get() = status == 0 || status == 408 || status == 429 || status >= 500

/** Connect and read limits for the school's JSON API; a stalled request must end in a retry state. */
internal const val CONNECT_TIMEOUT_MS = 10_000
internal const val READ_TIMEOUT_MS = 20_000

/**
 * Classifies [error] (or one of its causes) as a transport failure; null when it is something else:
 * a server problem, a cancellation, or a programming error that must stay visible in tests.
 */
fun transportFailureOf(error: Throwable): TransportFailure? {
    if (error is TimeoutCancellationException) return TransportFailure.Timeout
    if (error is CancellationException) return null
    if (error is ProblemException || error is com.manbitna.api.ProblemException) return null
    // The most specific cause decides: an I/O wrapper around a timeout is a timeout.
    val chain = generateSequence(error) { it.cause }.take(8).toList()
    return when {
        chain.any(::isTimeout) -> TransportFailure.Timeout
        chain.any { it is JSONException || isDecodingFailure(it) } -> TransportFailure.Unrecognized
        chain.any { it is IOException } -> TransportFailure.Offline
        else -> null
    }
}

private fun isTimeout(error: Throwable): Boolean =
    error is InterruptedIOException || classNames(error).any { it.endsWith("TimeoutException") }

/** Decoding failures of the Ktor client, matched by name so this file needs no Ktor import. */
private val DECODING_FAILURES = setOf(
    "kotlinx.serialization.SerializationException",
    "io.ktor.client.call.NoTransformationFoundException",
    "io.ktor.serialization.ContentConvertException",
)

private fun isDecodingFailure(error: Throwable): Boolean = classNames(error).any { it in DECODING_FAILURES }

private fun classNames(error: Throwable): Sequence<String> =
    generateSequence<Class<*>>(error.javaClass) { it.superclass }.map { it.name }

/**
 * Runs one HTTP exchange; a transport failure leaves as a [ProblemException] with a
 * [TransportFailure] code, every other exception unchanged.
 */
internal inline fun <T> translatingTransport(block: () -> T): T = try {
    block()
} catch (e: ProblemException) {
    throw e
} catch (e: CancellationException) {
    if (e is TimeoutCancellationException) throw ProblemException(TransportFailure.Timeout.problem())
    throw e
} catch (e: Exception) {
    val failure = transportFailureOf(e) ?: throw e
    throw ProblemException(failure.problem())
}

/** A 2xx body the clients can parse: JSON object or array text, else an unrecognised answer. */
internal fun requireJsonBody(text: String): String {
    val first = text.firstOrNull { !it.isWhitespace() }
    if (first != null && first != '{' && first != '[') throw ProblemException(TransportFailure.Unrecognized.problem())
    return text
}
