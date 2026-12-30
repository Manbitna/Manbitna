package com.manbitna.app.admin.settings

import com.manbitna.api.BrandingCatalog
import com.manbitna.api.Campus
import com.manbitna.api.ManbitnaApi
import com.manbitna.api.PaletteDto
import com.manbitna.api.ProblemException
import com.manbitna.api.SchoolSettings
import com.manbitna.api.SettingsUpdate
import com.manbitna.app.ui.FailureKind
import com.manbitna.app.ui.classifyFailure
import com.manbitna.app.ui.failureTitle
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class SettingsUiState(
    val loading: Boolean = false,
    val settings: SchoolSettings? = null,
    val catalog: BrandingCatalog? = null,
    val campuses: List<Campus> = emptyList(),
    val noticeCode: String? = null,
    /** The school's own localized sentence for a refusal the person can fix; never exception text. */
    val errorTitle: String? = null,
    /** Why a request failed when the school sent no sentence of its own (015 FR-039). */
    val failure: FailureKind? = null,
    val fieldErrors: Map<String, String> = emptyMap(),
) {
    /**
     * Catalog palettes available to choose from: offered palettes only, plus the school's current
     * palette if it has been retired (009 FR-010, 001 US2-5). Never arbitrary user colours.
     */
    val selectablePalettes: List<PaletteDto>
        get() {
            val offered = catalog?.palettes?.filter { it.status == "offered" }.orEmpty()
            val current = settings?.palette ?: return offered
            return if (offered.any { it.id == current.id }) offered else listOf(current) + offered
        }
}

/**
 * View-model for school settings, branding catalog, logo upload and campuses
 * (feature 001 T053, T058; US2, FR-002 to FR-004, FR-025).
 */
class SettingsViewModel(
    private val api: ManbitnaApi,
    private val membershipId: String,
    private val scope: CoroutineScope,
    private val onBrandingChanged: () -> Unit = {},
) {
    private val _state = MutableStateFlow(SettingsUiState())
    val state: StateFlow<SettingsUiState> = _state.asStateFlow()

    fun load() {
        scope.launch {
            _state.update { it.copy(loading = true, errorTitle = null, failure = null, fieldErrors = emptyMap()) }
            runCatching {
                val catalog = api.brandingCatalog()
                val settings = api.settings(membershipId)
                val campuses = api.campuses(membershipId)
                Triple(catalog, settings, campuses)
            }
                .onSuccess { (catalog, settings, campuses) ->
                    _state.update {
                        it.copy(
                            loading = false,
                            catalog = catalog,
                            settings = settings,
                            campuses = campuses,
                        )
                    }
                }
                .onFailure(::handleError)
        }
    }

    fun saveSettings(update: SettingsUpdate) {
        scope.launch {
            _state.update { it.copy(loading = true, errorTitle = null, failure = null, noticeCode = null, fieldErrors = emptyMap()) }
            runCatching { api.updateSettings(membershipId, update) }
                .onSuccess { saved ->
                    _state.update { it.copy(loading = false, settings = saved, noticeCode = "settings_saved") }
                    onBrandingChanged()
                }
                .onFailure(::handleError)
        }
    }

    fun uploadLogo(bytes: ByteArray, contentType: String) {
        scope.launch {
            _state.update { it.copy(loading = true, errorTitle = null, failure = null, noticeCode = null, fieldErrors = emptyMap()) }
            runCatching { api.uploadLogo(membershipId, bytes, contentType) }
                .onSuccess { identity ->
                    _state.update { cur ->
                        cur.copy(
                            loading = false,
                            settings = cur.settings?.copy(logoUrl = identity.logoUrl),
                            noticeCode = "logo_saved",
                        )
                    }
                    onBrandingChanged()
                }
                .onFailure(::handleError)
        }
    }

    fun removeLogo() {
        scope.launch {
            _state.update { it.copy(loading = true, errorTitle = null, failure = null, noticeCode = null) }
            runCatching { api.deleteLogo(membershipId) }
                .onSuccess { identity ->
                    _state.update { cur ->
                        cur.copy(
                            loading = false,
                            settings = cur.settings?.copy(logoUrl = identity.logoUrl),
                            noticeCode = "logo_removed",
                        )
                    }
                    onBrandingChanged()
                }
                .onFailure(::handleError)
        }
    }

    /** [onAdded] empties the field; a refused name stays in it. */
    fun addCampus(name: String, onAdded: () -> Unit = {}) {
        scope.launch {
            _state.update { it.copy(loading = true, errorTitle = null, failure = null, noticeCode = null, fieldErrors = emptyMap()) }
            runCatching { api.createCampus(membershipId, name.trim()) }
                .onSuccess { created ->
                    _state.update {
                        it.copy(
                            loading = false,
                            campuses = listOf(created) + it.campuses,
                            noticeCode = "campus_added",
                        )
                    }
                    onAdded()
                }
                .onFailure(::handleError)
        }
    }

    fun archiveCampus(campusId: String, reason: String) {
        scope.launch {
            _state.update { it.copy(loading = true, errorTitle = null, failure = null, noticeCode = null) }
            runCatching { api.archiveCampus(membershipId, campusId, reason) }
                .onSuccess { archived ->
                    _state.update {
                        it.copy(
                            loading = false,
                            campuses = it.campuses.map { c -> if (c.campusId == archived.campusId) archived else c },
                            noticeCode = "campus_archived",
                        )
                    }
                }
                .onFailure(::handleError)
        }
    }

    private fun handleError(err: Throwable) {
        val problem = (err as? ProblemException)?.problem
        val sentence = failureTitle(err)
        _state.update {
            it.copy(
                loading = false,
                errorTitle = sentence,
                failure = if (sentence == null) classifyFailure(err) else null,
                fieldErrors = problem?.errors ?: emptyMap(),
            )
        }
    }
}
