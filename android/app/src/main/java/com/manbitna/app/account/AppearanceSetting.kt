package com.manbitna.app.account

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRadioGroup
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.MbAppearance

/**
 * Per-account appearance setting (009 T073, FR-019).
 * Persists via `PATCH /me` (`accounts.appearance`: `system` | `light` | `dark`).
 */
@Composable
fun AppearanceSetting(
    current: MbAppearance,
    onSelect: (MbAppearance) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val space = LocalMbSpacing.current
    val options = listOf(
        MbOption(
            id = MbAppearance.System.apiValue,
            label = "حسب إعداد الجهاز",
            detail = "يتبع الوضع الفاتح أو الداكن في الهاتف.",
        ),
        MbOption(
            id = MbAppearance.Light.apiValue,
            label = "فاتح",
        ),
        MbOption(
            id = MbAppearance.Dark.apiValue,
            label = "داكن",
        ),
    )

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        MbRadioGroup(
            options = options,
            selectedId = current.apiValue,
            onSelect = { apiValue -> onSelect(MbAppearance.fromApi(apiValue)) },
            legend = "المظهر",
            enabled = enabled,
        )
    }
}
