package com.manbitna.app.attendance

import com.google.zxing.BarcodeFormat
import com.google.zxing.EncodeHintType
import com.google.zxing.qrcode.QRCodeWriter
import com.google.zxing.qrcode.decoder.ErrorCorrectionLevel
import java.nio.ByteBuffer
import java.util.Base64
import java.util.UUID
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec

/**
 * The teacher's changing code (feature 020, research R1): `MB1.T.<session>.<teacher>.<step>.<mac>`, made
 * offline from the key sent with the register. Held to `crates/domain/tests/fixtures/check_in_vectors.json`.
 */
object CheckInCode {
    const val STEP_SECONDS = 10L
    private const val MAC_BYTES = 10

    fun step(unixSeconds: Long): Long = Math.floorDiv(unixSeconds, STEP_SECONDS)

    fun phone(phoneKeyBase64: String, sessionId: String, teacherMembershipId: String, unixSeconds: Long): String {
        val step = step(unixSeconds)
        val session = bytes(sessionId)
        val mac = Mac.getInstance("HmacSHA256").apply {
            init(SecretKeySpec(Base64.getDecoder().decode(phoneKeyBase64), "HmacSHA256"))
            update("phone".toByteArray())
            update(session)
            update(ByteBuffer.allocate(8).putLong(step).array())
        }.doFinal().copyOf(MAC_BYTES)
        return "MB1.T.${b64(session)}.${b64(bytes(teacherMembershipId))}.$step.${b64(mac)}"
    }

    /** The QR as rows of dark modules, quiet zone included. The screen draws one square per `true`. */
    fun matrix(text: String): List<BooleanArray> {
        val m = QRCodeWriter().encode(
            text, BarcodeFormat.QR_CODE, 0, 0, mapOf(EncodeHintType.ERROR_CORRECTION to ErrorCorrectionLevel.M),
        )
        return List(m.height) { y -> BooleanArray(m.width) { x -> m.get(x, y) } }
    }

    private fun bytes(uuid: String): ByteArray = UUID.fromString(uuid).let {
        ByteBuffer.allocate(16).putLong(it.mostSignificantBits).putLong(it.leastSignificantBits).array()
    }

    private fun b64(value: ByteArray): String = Base64.getUrlEncoder().withoutPadding().encodeToString(value)
}
