package com.manbitna.app.home

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.CancellationException

/**
 * Loads one value for a page that sits in the shell's frame: a skeleton while it loads, the failure with
 * a retry when it does not, then [content] with a way to load it again. Nothing shows an exception text.
 */
@Composable
internal fun <T : Any> Loaded(
    key: Any,
    load: suspend () -> T,
    modifier: Modifier = Modifier,
    content: @Composable (value: T, reload: () -> Unit) -> Unit,
) {
    val space = LocalMbSpacing.current
    var value by remember(key) { mutableStateOf<T?>(null) }
    var failure by remember(key) { mutableStateOf<Throwable?>(null) }
    var attempt by remember(key) { mutableIntStateOf(0) }
    LaunchedEffect(key, attempt) {
        failure = null
        try {
            value = load()
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            failure = error
        }
    }
    val loaded = value
    when {
        loaded != null -> content(loaded) { attempt++ }
        failure != null -> Column(modifier.padding(space.s4)) {
            MbBanner(
                kind = MbBannerKind.Error,
                text = failureText(failure!!),
                actionLabel = stringResource(R.string.sync_retry),
                onAction = { attempt++ },
            )
        }
        else -> MbSkeleton(rows = 4, modifier = modifier.padding(space.s4))
    }
}
