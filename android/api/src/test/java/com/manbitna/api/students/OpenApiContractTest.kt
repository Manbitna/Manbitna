package com.manbitna.api.students

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class OpenApiContractTest {
    @Test
    fun generatedContractCoversAllOperationsFrom002OpenApiSpec() {
        val ops = OpenApi002Contract.OPERATIONS
        assertEquals("002 OpenAPI contract must generate all 38 operations", 38, ops.size)
        assertTrue(ops.contains(OpenApiOperation("GET", "/m/{membershipId}/students")))
        assertTrue(ops.contains(OpenApiOperation("POST", "/m/{membershipId}/students")))
        assertTrue(ops.contains(OpenApiOperation("POST", "/m/{membershipId}/students/print")))
        assertTrue(ops.contains(OpenApiOperation("PUT", "/m/{membershipId}/student-imports/{batchId}/chunks/{chunkIndex}")))
        assertTrue(ops.contains(OpenApiOperation("GET", "/m/{membershipId}/children/{studentId}")))
        assertTrue(ops.contains(OpenApiOperation("GET", "/m/{membershipId}/me/student")))
        assertTrue(ops.contains(OpenApiOperation("POST", "/m/{membershipId}/guardians/{guardianId}/merge")))
        assertTrue(ops.contains(OpenApiOperation("GET", "/m/{membershipId}/student-imports/{batchId}/left-out")))
    }
}
