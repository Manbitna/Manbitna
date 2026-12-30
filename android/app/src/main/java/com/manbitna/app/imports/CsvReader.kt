package com.manbitna.app.imports

import com.manbitna.api.students.ImportGuardianInput
import com.manbitna.api.students.ImportRowInput
import com.manbitna.api.students.ImportStudentInput
import java.nio.ByteBuffer
import java.nio.charset.Charset
import java.nio.charset.CodingErrorAction
import java.nio.charset.StandardCharsets
import java.text.Normalizer

data class RawGridRow(
    val rowNo: Int,
    val cells: List<String>,
)

data class ParsedSpreadsheet(
    val format: String,
    val header: List<String>,
    val rows: List<RawGridRow>,
)

/**
 * CSV reader and column-mapping engine with exact parity to `static/js/import.js` (002 research R10, R15).
 * Decodes strict UTF-8 (BOM stripped) with Windows-1256 fallback, detects `,`, `;` or tab from the
 * header line, handles RFC 4180 quotes, and emits canonical [ImportRowInput] values.
 */
object CsvReader {
    const val MAX_ROWS = 2000
    const val CHUNK_SIZE = 50

    fun isXlsx(bytes: ByteArray): Boolean =
        bytes.size >= 2 && bytes[0] == 0x50.toByte() && bytes[1] == 0x4B.toByte()

    fun decode(bytes: ByteArray): String {
        val decoder = StandardCharsets.UTF_8.newDecoder()
            .onMalformedInput(CodingErrorAction.REPORT)
            .onUnmappableCharacter(CodingErrorAction.REPORT)
        return try {
            decoder.decode(ByteBuffer.wrap(bytes)).toString()
        } catch (_: CharacterCodingException) {
            String(bytes, Charset.forName("windows-1256"))
        }
    }

    fun parseRows(rawText: String): List<RawGridRow> {
        val text = if (rawText.startsWith('\uFEFF')) rawText.substring(1) else rawText
        val nl = text.indexOfFirst { it == '\r' || it == '\n' }
        val head = if (nl < 0) text else text.substring(0, nl)
        val delimiter = listOf(',', ';', '\t')
            .maxBy { d -> head.count { it == d } + 1 }

        val out = mutableListOf<List<String>>()
        var row = mutableListOf<String>()
        val field = StringBuilder()
        var inQuotes = false
        var i = 0
        while (i < text.length) {
            val c = text[i]
            if (inQuotes) {
                if (c != '"') {
                    field.append(c)
                } else if (i + 1 < text.length && text[i + 1] == '"') {
                    field.append('"')
                    i++
                } else {
                    inQuotes = false
                }
            } else if (c == '"' && field.isEmpty()) {
                inQuotes = true
            } else if (c == delimiter) {
                row.add(field.toString())
                field.setLength(0)
            } else if (c == '\n' || c == '\r') {
                if (c == '\r' && i + 1 < text.length && text[i + 1] == '\n') i++
                row.add(field.toString())
                out.add(row)
                row = mutableListOf()
                field.setLength(0)
            } else {
                field.append(c)
            }
            i++
        }
        if (field.isNotEmpty() || row.isNotEmpty()) {
            row.add(field.toString())
            out.add(row)
        }
        return out.mapIndexed { idx, cells -> RawGridRow(rowNo = idx + 1, cells = cells) }
    }

    fun read(bytes: ByteArray): ParsedSpreadsheet {
        val grid = parseRows(decode(bytes)).filter { r -> r.cells.any { it.trim().isNotEmpty() } }
        if (grid.isEmpty()) throw IllegalArgumentException("empty")
        return ParsedSpreadsheet(
            format = "csv",
            header = grid.first().cells.map { it.trim() },
            rows = grid.drop(1).map { r -> RawGridRow(r.rowNo, r.cells.map { it.trim() }) },
        )
    }

    fun readAuto(bytes: ByteArray): ParsedSpreadsheet =
        if (isXlsx(bytes)) XlsxReader.read(bytes) else read(bytes)
}

/**
 * Header synonym matching and canonical row builder — exact mirror of `suggest()` and `toRows()`
 * in `static/js/import.js`.
 */
object ImportMapper {
    private val keys: List<Pair<String, Set<String>>> = listOf(
        "g.phone" to "هاتف الهاتف جوال الجوال موبايل tel telephone phone mobile portable gsm whatsapp واتساب",
        "g.email" to "بريد البريد ايميل الايميل email mail courriel",
        "g.relationship" to "صله القرابه قرابه علاقه relation relationship lien parente",
        "g.is_payer" to "دافع الدافع payer payeur",
        "s.adult_learner" to "بالغ بالغون adult adulte",
        "s.school_number" to "رقم الرقم num numero no id matricule n",
        "s.date_of_birth" to "الميلاد ميلاد birth birthdate dob naissance ne nee birthday",
        "s.sex" to "الجنس جنس sex sexe gender genre",
        "s.enrolled_on" to "التسجيل تسجيل الالتحاق enrolment enrollment inscription enrolled",
        "s.group" to "المجموعه مجموعه الفوج فوج القسم قسم الصف صف الحلقه حلقه group groupe class classe",
        "*.name" to "اسم الاسم name nom prenom الطالب التلميذ student eleve",
    ).map { (k, w) -> k to w.split(' ').toSet() }

    private val guardianWords =
        "ولي الولي اولياء الاب الام اب ام parent parents guardian tuteur pere mere father mother".split(' ').toSet()
    private val latinWords = "اللاتيني لاتيني latin latine".split(' ').toSet()
    private val nthWords: List<Pair<Set<String>, Int>> = listOf(
        "ثاني الثاني ثانيه الثانيه second deuxieme 2eme".split(' ').toSet() to 2,
        "ثالث الثالث ثالثه الثالثه third troisieme 3eme".split(' ').toSet() to 3,
    )

    private val marksRegex = Regex("[\u0300-\u036F\u0610-\u061A\u064B-\u065F\u0640]")
    private val nonWordRegex = Regex("[^a-z0-9\u0600-\u06FF]+")
    private val latinLetterRegex = Regex("[a-zA-Z]")
    private val arabicLetterRegex = Regex("[\u0600-\u06FF]")
    private val slotDigitRegex = Regex("[123]")

    fun foldDigits(input: String): String = buildString(input.length) {
        for (c in input) {
            when (c) {
                in '\u0660'..'\u0669' -> append(('0'.code + (c.code - 0x0660)).toChar())
                in '\u06F0'..'\u06F9' -> append(('0'.code + (c.code - 0x06F0)).toChar())
                else -> append(c)
            }
        }
    }

    private fun words(header: String): List<String> {
        val folded = foldDigits(header).lowercase()
            .replace('أ', 'ا').replace('إ', 'ا').replace('آ', 'ا')
            .replace('ى', 'ي').replace('ة', 'ه')
        val normalized = Normalizer.normalize(folded, Normalizer.Form.NFD)
        return nonWordRegex.replace(marksRegex.replace(normalized, ""), " ").trim().split(' ')
    }

    fun suggest(header: List<String>): Map<Int, String> {
        val map = linkedMapOf<Int, String>()
        val taken = mutableSetOf<String>()
        header.forEachIndexed { idx, h ->
            val w = words(h)
            val hit = keys.firstOrNull { (_, list) -> w.any { it in list } } ?: return@forEachIndexed
            var key = hit.first
            if (key == "*.name") {
                val isGuardian = w.any { it in guardianWords }
                val isLatin = w.any { it in latinWords } ||
                    (latinLetterRegex.containsMatchIn(h) && !arabicLetterRegex.containsMatchIn(h))
                key = "${if (isGuardian) "g" else "s"}.name_${if (isLatin) "latin" else "ar"}"
            }
            if (key.startsWith("g.")) {
                val nth = nthWords.firstOrNull { (list, _) -> w.any { it in list } }?.second
                val digit = slotDigitRegex.find(foldDigits(h))?.value?.toIntOrNull()
                key = "g${nth ?: digit ?: 1}.${key.removePrefix("g.")}"
            }
            if (taken.add(key)) {
                map[idx] = key
            }
        }
        return map
    }

    fun toCanonicalRows(rows: List<RawGridRow>, mapping: Map<Int, String>): List<ImportRowInput> =
        rows.map { r ->
            var nameAr: String? = null
            var nameLatin: String? = null
            var dob: String? = null
            var sex: String? = null
            var schoolNumber: String? = null
            var enrolledOn: String? = null
            var adultLearner: String? = null
            var group: String? = null
            val slots = sortedMapOf<String, MutableMap<String, String>>()

            for ((col, key) in mapping) {
                val value = r.cells.getOrNull(col)?.trim().orEmpty()
                if (value.isEmpty()) continue
                val dot = key.indexOf('.')
                if (dot < 0) continue
                val who = key.substring(0, dot)
                val field = key.substring(dot + 1)
                if (who == "s") {
                    when (field) {
                        "name_ar" -> nameAr = value
                        "name_latin" -> nameLatin = value
                        "date_of_birth" -> dob = value
                        "sex" -> sex = value
                        "school_number" -> schoolNumber = value
                        "enrolled_on" -> enrolledOn = value
                        "adult_learner" -> adultLearner = value
                        "group" -> group = value
                    }
                } else {
                    slots.getOrPut(who) { mutableMapOf() }[field] = value
                }
            }

            val guardians = slots.values.map { g ->
                ImportGuardianInput(
                    nameAr = g["name_ar"],
                    nameLatin = g["name_latin"],
                    relationship = g["relationship"],
                    phone = g["phone"],
                    email = g["email"],
                    priority = g["priority"],
                    receivesAttendance = g["receives_attendance"],
                    canSeeCharges = g["can_see_charges"],
                    isPayer = g["is_payer"],
                )
            }
            ImportRowInput(
                rowNo = r.rowNo,
                student = ImportStudentInput(
                    nameAr = nameAr,
                    nameLatin = nameLatin,
                    dateOfBirth = dob,
                    sex = sex,
                    schoolNumber = schoolNumber,
                    enrolledOn = enrolledOn,
                    adultLearner = adultLearner,
                    group = group,
                ),
                guardians = guardians,
            )
        }
}
