package com.manbitna.app.admin.settings

import com.manbitna.api.*
import com.manbitna.app.auth.StubManbitnaApi
import com.manbitna.app.auth.samplePalette
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Unit tests verifying only catalog choices are offered for branding (feature 001 T053; US2-5). */
@OptIn(ExperimentalCoroutinesApi::class)
class SettingsViewModelTest {
    @Test
    fun offersOnlyCatalogPalettesAndTypefaces() = runTest {
        val offeredSidr = samplePalette("sidr")
        val offeredNour = samplePalette("nour")
        val retiredOther = samplePalette("old").copy(status = "retired")
        val api = FakeSettingsApi(
            catalog = BrandingCatalog(
                palettes = listOf(offeredSidr, offeredNour, retiredOther),
                typefaces = listOf("readex_pro", "rubik"),
            ),
            currentSettings = sampleSettings(offeredSidr),
        )
        var brandingCallbackCount = 0
        val vm = SettingsViewModel(api, "m-dir", this, onBrandingChanged = { brandingCallbackCount++ })

        vm.load()
        advanceUntilIdle()

        assertEquals(listOf("sidr", "nour"), vm.state.value.selectablePalettes.map { it.id })
        assertEquals(listOf("readex_pro", "rubik"), vm.state.value.selectableTypefaces)

        vm.saveSettings(SettingsUpdate(paletteId = "nour", typeface = "rubik"))
        advanceUntilIdle()
        assertEquals("nour", vm.state.value.settings?.palette?.id)
        assertEquals("rubik", vm.state.value.settings?.typeface)
        assertEquals(1, brandingCallbackCount)
    }

    @Test
    fun keepsSchoolsOwnRetiredPaletteSelectableWhileExcludingOtherRetiredPalettes() = runTest {
        val retiredCurrent = samplePalette("legacy").copy(status = "retired")
        val offeredSidr = samplePalette("sidr")
        val api = FakeSettingsApi(
            catalog = BrandingCatalog(palettes = listOf(offeredSidr), typefaces = listOf("readex_pro", "rubik")),
            currentSettings = sampleSettings(retiredCurrent),
        )
        val vm = SettingsViewModel(api, "m-dir", this)

        vm.load()
        advanceUntilIdle()

        assertEquals(listOf("legacy", "sidr"), vm.state.value.selectablePalettes.map { it.id })
    }

    @Test
    fun serverValidationFailureSurfacesFieldErrors() = runTest {
        val api = FakeSettingsApi(
            catalog = BrandingCatalog(palettes = listOf(samplePalette("sidr")), typefaces = listOf("readex_pro")),
            currentSettings = sampleSettings(samplePalette("sidr")),
            failOnUpdate = Problem(
                title = "تعذّر حفظ الإعدادات",
                status = 422,
                code = "validation_failed",
                errors = mapOf("palette_id" to "هذه اللوحة غير متاحة. اختر لوحة من القائمة."),
            ),
        )
        val vm = SettingsViewModel(api, "m-dir", this)
        vm.load()
        advanceUntilIdle()

        vm.saveSettings(SettingsUpdate(paletteId = "custom"))
        advanceUntilIdle()
        assertTrue(vm.state.value.fieldErrors.containsKey("palette_id"))
    }

    private fun sampleSettings(palette: PaletteDto) = SchoolSettings(
        schoolId = "s1",
        slug = "sidr",
        nameAr = "مدرسة السدر",
        palette = palette,
        typeface = "readex_pro",
        timezone = "Africa/Algiers",
        currency = "DZD",
        digitSystem = "latn",
        monthNames = "maghreb",
        calendarDisplay = "both",
        weekendDays = listOf(5, 6),
        defaultLanguage = "ar",
        attendanceMode = "daily",
        enabledLanguages = listOf("ar"),
    )

    private class FakeSettingsApi(
        private val catalog: BrandingCatalog,
        private var currentSettings: SchoolSettings,
        private val failOnUpdate: Problem? = null,
    ) : StubManbitnaApi() {
        override suspend fun brandingCatalog() = catalog
        override suspend fun settings(membershipId: String) = currentSettings
        override suspend fun updateSettings(membershipId: String, update: SettingsUpdate): SchoolSettings {
            failOnUpdate?.let { throw ProblemException(it) }
            val nextPalette = catalog.palettes.firstOrNull { it.id == update.paletteId } ?: currentSettings.palette
            currentSettings = currentSettings.copy(
                palette = nextPalette,
                typeface = update.typeface ?: currentSettings.typeface,
            )
            return currentSettings
        }
    }
}
