package com.manbitna.app.api

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.SerializationException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.fail
import org.junit.Test
import java.io.IOException
import java.net.ConnectException
import java.net.ServerSocket
import java.net.SocketTimeoutException
import java.net.UnknownHostException

/**
 * 015 FR-030/FR-039: a request without a usable answer becomes a [ProblemException] with a
 * [TransportFailure] code (status 0), never a raw exception; a server answer keeps its status.
 */
class TransportTest {
    @Test
    fun classifiesTransportFailuresAndLeavesEverythingElseAlone() {
        assertEquals(TransportFailure.Offline, transportFailureOf(UnknownHostException("manbitna.com")))
        assertEquals(TransportFailure.Offline, transportFailureOf(ConnectException("refused")))
        assertEquals(TransportFailure.Timeout, transportFailureOf(SocketTimeoutException("read timed out")))
        assertEquals(TransportFailure.Timeout, transportFailureOf(IOException("wrapped", SocketTimeoutException())))
        assertEquals(TransportFailure.Unrecognized, transportFailureOf(SerializationException("not JSON")))
        assertNull(transportFailureOf(ProblemException(ApiProblem(401, "unauthenticated", ""))))
        assertNull(transportFailureOf(com.manbitna.api.ProblemException(com.manbitna.api.Problem(title = "", status = 500, code = "internal"))))
        assertNull(transportFailureOf(CancellationException("left the screen")))
        assertNull(transportFailureOf(IllegalStateException("a bug stays a bug")))
    }

    @Test
    fun retryableMeansNoAnswerOrATemporaryServerFailure() {
        assertEquals(true, TransportFailure.Offline.problem().isRetryable)
        assertEquals(true, ApiProblem(503, "http_503", "").isRetryable)
        assertEquals(true, ApiProblem(429, "rate_limited", "").isRetryable)
        assertEquals(false, ApiProblem(401, "unauthenticated", "").isRetryable)
        assertEquals(false, ApiProblem(403, "forbidden", "").isRetryable)
        assertEquals(TransportFailure.Timeout, TransportFailure.Timeout.problem().transportFailure)
        assertNull(ApiProblem(403, "network_unavailable", "").transportFailure)
    }

    @Test
    fun aClosedPortIsReportedAsOfflineByBothClients(): Unit = runBlocking {
        val port = ServerSocket(0).use { it.localPort }
        val root = "http://127.0.0.1:$port"
        expectProblem("network_unavailable", 0) { HttpAttendanceApi(root, "m-1", "tok").listMyRegisters("2026-11-01", "2026-11-02") }
        expectProblem("network_unavailable", 0) { HttpSchedulingApi(root, "m-1", "tok").getMySessions("2026-11-01", "2026-11-02") }
    }

    @Test
    fun aWifiSignInPageIsAnUnrecognisedAnswerNotACrash(): Unit = runBlocking {
        TinyServer(200, "text/html", "<html><body>Sign in to the Wi-Fi</body></html>").use { server ->
            expectProblem("unrecognized_response", 0) { HttpAttendanceApi(server.root, "m-1", "tok").getRegister("s-1") }
            expectProblem("unrecognized_response", 0) { HttpSchedulingApi(server.root, "m-1", "tok").getMySessions("2026-11-01", "2026-11-02") }
        }
    }

    @Test
    fun aServerRefusalKeepsItsStatusAndTheLanguageIsSent(): Unit = runBlocking {
        TinyServer(403, "text/html", "<html>Forbidden</html>").use { server ->
            val clients = SchoolClients("${server.root}/api/v1", "m-1", "tok") { "fr" }
            val problem = expectProblem(null, 403) { clients.attendance.getRegister("s-1") }
            assertEquals("an HTML error page never becomes the message", "", problem.title)
            assertEquals("fr", server.header("accept-language"))
        }
    }

    /** Answers every request on a local port with one fixed response; records the last request's headers. */
    private class TinyServer(status: Int, contentType: String, body: String) : AutoCloseable {
        private val socket = ServerSocket(0)
        private val headers = java.util.concurrent.ConcurrentHashMap<String, String>()
        val root = "http://127.0.0.1:${socket.localPort}"
        private val thread = Thread {
            val bytes = body.toByteArray()
            while (!socket.isClosed) {
                val client = runCatching { socket.accept() }.getOrNull() ?: break
                client.use { c ->
                    val reader = c.getInputStream().bufferedReader()
                    var line = reader.readLine()
                    while (!line.isNullOrEmpty()) {
                        line.split(":", limit = 2).takeIf { it.size == 2 }?.let { (k, v) -> headers[k.trim().lowercase()] = v.trim() }
                        line = reader.readLine()
                    }
                    val head = "HTTP/1.1 $status X\r\nContent-Type: $contentType\r\nContent-Length: ${bytes.size}\r\nConnection: close\r\n\r\n"
                    c.getOutputStream().apply { write(head.toByteArray()); write(bytes); flush() }
                }
            }
        }.apply { isDaemon = true; start() }

        fun header(name: String): String? = headers[name]

        override fun close() {
            socket.close()
            thread.join(1_000)
        }
    }

    private suspend fun expectProblem(code: String?, status: Int, call: suspend () -> Unit): ApiProblem {
        try {
            call()
        } catch (e: ProblemException) {
            if (code != null) assertEquals(code, e.problem.code)
            assertEquals(status, e.problem.status)
            return e.problem
        }
        fail("expected a ProblemException")
        error("unreachable")
    }
}
