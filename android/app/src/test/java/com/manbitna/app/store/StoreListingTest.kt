package com.manbitna.app.store

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer

/**
 * 034 FR-009, FR-017, FR-018, SC-004: the Google Play listing in `android/fastlane/metadata/android`
 * is complete and within Google Play's limits. Whether its images match the goldens is checked by
 * the `verifyStoreListing` Gradle task, which can decode PNGs (this source set has no java.awt).
 */
class StoreListingTest {
    private val listing = File("../fastlane/metadata/android")
    private val goldens = File("src/test/snapshots/images")
    private val play = File("../../brand/export/play")
    private val locales = mapOf("ar" to "ar", "fr-FR" to "fr", "en-US" to "en")
    private val RGB = 2
    private val limits = mapOf("title.txt" to 30, "short_description.txt" to 80, "full_description.txt" to 4000)

    @Test
    fun textsAreWithinGooglePlayLimits() {
        for (loc in locales.keys) for ((name, max) in limits) {
            val file = listing.resolve("$loc/$name")
            assertTrue("$file is missing", file.isFile)
            val text = file.readText()
            val length = text.codePointCount(0, text.length)
            assertTrue("$file is empty", text.isNotBlank())
            assertTrue("$file has $length characters, the limit is $max", length <= max)
            assertTrue("$file contains an emoji", text.codePoints().noneMatch(::isEmoji))
        }
    }

    @Test
    fun iconAndFeatureGraphicAreThe009Exports() {
        for (loc in locales.keys) {
            assertArrayEquals("$loc icon is stale", play.resolve("icon-512.png").readBytes(), listing.resolve("$loc/images/icon.png").readBytes())
            val feature = listing.resolve("$loc/images/featureGraphic.png")
            assertEquals("$loc feature graphic size", 1024 to 500, pngSize(feature))
            assertEquals("$loc feature graphic must have no alpha", RGB, colourType(feature))
        }
    }

    @Test
    fun screenshotsAreFullSizeAndOpaque() {
        val names = locales.keys.map { loc -> loc to shots(loc).map { it.name } }
        val first = names.first().second
        assertTrue("Google Play needs 4 to 8 phone screenshots, found ${first.size}", first.size in 4..8)
        for ((loc, list) in names) assertEquals("$loc screenshots differ from ar", first, list)

        for ((loc, lang) in locales) for (shot in shots(loc)) {
            val (n, id) = shot.nameWithoutExtension.split("_", limit = 2)
            assertTrue("No golden for $loc/$id", goldens.listFiles().orEmpty().any { it.name.endsWith("_store_${n}_${id}_$lang.png") })
            assertEquals("$loc/${shot.name} size", 1080 to 1920, pngSize(shot))
            assertEquals("$loc/${shot.name} must have no alpha", RGB, colourType(shot))
        }
    }

    private fun shots(loc: String) = listing.resolve("$loc/images/phoneScreenshots").listFiles().orEmpty()
        .filter { it.extension == "png" }.sortedBy { it.name }

    /** Width and height from the PNG header (the test source set has no java.awt). */
    private fun pngSize(file: File): Pair<Int, Int> {
        val header = ByteBuffer.wrap(file.inputStream().use { it.readNBytes(24) })
        return header.getInt(16) to header.getInt(20)
    }

    /** PNG colour type byte: 2 is truecolour without alpha. */
    private fun colourType(file: File) = file.inputStream().use { it.readNBytes(26) }[25].toInt()

    private fun isEmoji(cp: Int) = cp in 0x1F000..0x1FAFF || cp in 0x2600..0x27BF || cp == 0xFE0F
}
