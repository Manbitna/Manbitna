package com.manbitna.app.imports

import com.manbitna.api.students.ImportGuardianInput
import com.manbitna.api.students.ImportRowInput
import com.manbitna.api.students.ImportStudentInput
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File

/**
 * Parser parity suite (002 T072, research R15): feeds every file of `tools/seed/fixtures/roster-sample*`
 * through [CsvReader] and [XlsxReader] + [ImportMapper] and asserts exact equality with
 * `tools/seed/fixtures/roster-sample.canonical.json` — the same golden file Playwright checks for
 * `static/js/import.js`.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class CanonicalRowsParityTest {

    private fun fixturesDir(): File {
        val candidates = listOf(
            File("../../tools/seed/fixtures"),
            File("../tools/seed/fixtures"),
            File("tools/seed/fixtures"),
        )
        return candidates.first { it.isDirectory && File(it, "roster-sample.canonical.json").isFile }
    }

    private fun loadCanonical(): Triple<List<String>, Map<Int, String>, List<ImportRowInput>> {
        val json = JSONObject(File(fixturesDir(), "roster-sample.canonical.json").readText(Charsets.UTF_8))
        val headerArr = json.getJSONArray("header")
        val header = List(headerArr.length()) { headerArr.getString(it) }
        val mapObj = json.getJSONObject("mapping")
        val mapping = linkedMapOf<Int, String>()
        val keys = mapObj.keys()
        while (keys.hasNext()) {
            val k = keys.next()
            mapping[k.toInt()] = mapObj.getString(k)
        }
        val rowsArr = json.getJSONArray("rows")
        val rows = List(rowsArr.length()) { i ->
            val r = rowsArr.getJSONObject(i)
            val s = r.getJSONObject("student")
            val gArr = r.getJSONArray("guardians")
            ImportRowInput(
                rowNo = r.getInt("row_no"),
                student = ImportStudentInput(
                    nameAr = s.optString("name_ar").ifEmpty { null },
                    nameLatin = s.optString("name_latin").ifEmpty { null },
                    dateOfBirth = s.optString("date_of_birth").ifEmpty { null },
                    sex = s.optString("sex").ifEmpty { null },
                    schoolNumber = s.optString("school_number").ifEmpty { null },
                    enrolledOn = s.optString("enrolled_on").ifEmpty { null },
                    adultLearner = s.optString("adult_learner").ifEmpty { null },
                ),
                guardians = List(gArr.length()) { gi ->
                    val g = gArr.getJSONObject(gi)
                    ImportGuardianInput(
                        nameAr = g.optString("name_ar").ifEmpty { null },
                        nameLatin = g.optString("name_latin").ifEmpty { null },
                        relationship = g.optString("relationship").ifEmpty { null },
                        phone = g.optString("phone").ifEmpty { null },
                        email = g.optString("email").ifEmpty { null },
                        priority = g.optString("priority").ifEmpty { null },
                        receivesAttendance = g.optString("receives_attendance").ifEmpty { null },
                        canSeeCharges = g.optString("can_see_charges").ifEmpty { null },
                        isPayer = g.optString("is_payer").ifEmpty { null },
                    )
                },
            )
        }
        return Triple(header, mapping, rows)
    }

    @Test
    fun allSampleFilesMatchCanonicalGoldenJson() {
        val (expectedHeader, expectedMapping, expectedRows) = loadCanonical()
        val files = listOf(
            "roster-sample.csv" to "csv",
            "roster-sample-semicolon.csv" to "csv",
            "roster-sample-windows-1256.csv" to "csv",
            "roster-sample.xlsx" to "xlsx",
        )
        for ((name, expectedFormat) in files) {
            val bytes = File(fixturesDir(), name).readBytes()
            val parsed = CsvReader.readAuto(bytes)
            assertEquals("$name format", expectedFormat, parsed.format)
            assertEquals("$name header", expectedHeader, parsed.header)
            val suggested = ImportMapper.suggest(parsed.header)
            assertEquals("$name suggested mapping", expectedMapping, suggested)
            val canonical = ImportMapper.toCanonicalRows(parsed.rows, suggested)
            assertEquals("$name canonical rows", expectedRows, canonical)
        }
    }

    @Test
    fun csvHandlesBomQuotedFieldsTabsAndBlankRows() {
        val text = "\uFEFFName\tDOB\tPhone\r\n\"Ali, \"\"Jr\"\"\"\t2015-01-01\t0555112233\r\n\t\t\r\n\"Sara\nB\"\t2016-02-02\t0555445566"
        val parsed = CsvReader.read(text.toByteArray(Charsets.UTF_8))
        assertEquals(listOf("Name", "DOB", "Phone"), parsed.header)
        assertEquals(2, parsed.rows.size)
        assertEquals(2, parsed.rows[0].rowNo)
        assertEquals(listOf("Ali, \"Jr\"", "2015-01-01", "0555112233"), parsed.rows[0].cells)
        assertEquals(4, parsed.rows[1].rowNo)
        assertEquals(listOf("Sara\nB", "2016-02-02", "0555445566"), parsed.rows[1].cells)
    }

    @Test
    fun headerSuggestionsMatchFrenchAndEnglishAndClaimEachFieldOnce() {
        val map = ImportMapper.suggest(
            listOf("Nom élève", "Date de naissance", "Sexe", "Nom parent 1", "Téléphone 1", "Guardian 2 name", "Phone 2", "Name"),
        )
        assertEquals("s.name_latin", map[0])
        assertEquals("s.date_of_birth", map[1])
        assertEquals("s.sex", map[2])
        assertEquals("g1.name_latin", map[3])
        assertEquals("g1.phone", map[4])
        assertEquals("g2.name_latin", map[5])
        assertEquals("g2.phone", map[6])
        // Duplicate student Latin name header must not overwrite the first claim.
        assertEquals(null, map[7])
    }

    @Test
    fun emptyAndInvalidFilesThrow() {
        assertThrows(IllegalArgumentException::class.java) { CsvReader.read("   \n  ".toByteArray()) }
        assertThrows(IllegalArgumentException::class.java) { XlsxReader.read(byteArrayOf(0x50, 0x4B, 0, 0)) }
    }
}
