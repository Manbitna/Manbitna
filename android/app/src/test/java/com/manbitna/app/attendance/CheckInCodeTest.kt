package com.manbitna.app.attendance

import java.io.File
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class CheckInCodeTest {
    // Unit tests run from android/app.
    private val vectors =
        Json.parseToJsonElement(File("../../crates/domain/tests/fixtures/check_in_vectors.json").readText()).jsonObject

    private fun text(key: String) = vectors.getValue(key).jsonPrimitive.content

    @Test
    fun theCodesMatchTheServersVectors() {
        for (v in vectors.getValue("phone").jsonArray.map { it.jsonObject }) {
            val code = CheckInCode.phone(
                text("phone_key_b64"), text("session"), text("teacher"), v.getValue("unix_seconds").jsonPrimitive.long,
            )
            assertEquals(v.getValue("code").jsonPrimitive.content, code)
        }
    }

    @Test
    fun theQrIsSquareAndHasDarkModules() {
        val rows = CheckInCode.matrix(vectors.getValue("phone").jsonArray[0].jsonObject.getValue("code").jsonPrimitive.content)
        assertTrue(rows.size >= 21 && rows.all { it.size == rows.size })
        assertTrue(rows.any { row -> row.any { it } })
    }
}
