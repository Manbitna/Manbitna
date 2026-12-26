package com.manbitna.app.inbox

import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.manbitna.api.ProblemException
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbType
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.UUID
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

internal fun inboxCommandKey(): String = UUID.randomUUID().toString()

internal class InboxActions(private val scope: CoroutineScope) {
    var busy by mutableStateOf(false)
        private set
    var error by mutableStateOf<Exception?>(null)
        private set
    private var retry: (suspend () -> Unit)? = null

    fun run(action: suspend () -> Unit) {
        if (busy) return
        busy = true
        error = null
        scope.launch {
            try {
                action()
                retry = null
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (failure: Exception) {
                error = failure
                val ambiguous = failure !is ProblemException || failure.problem.status >= 500
                retry = action.takeIf { ambiguous }
            } finally {
                busy = false
            }
        }
    }

    /** A load in the caller's coroutine (a [com.manbitna.app.home.LoadEffect]); false when it failed. */
    suspend fun load(action: suspend () -> Unit): Boolean {
        busy = true
        error = null
        return try {
            action()
            retry = null
            true
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (failure: Exception) {
            error = failure
            false
        } finally {
            busy = false
        }
    }

    fun write(action: suspend (command: String) -> Unit) {
        val key = inboxCommandKey()
        run { action(key) }
    }

    fun retry(fallback: (() -> Unit)?) {
        val previous = retry
        if (previous != null) run(previous) else fallback?.invoke()
    }

    val canRetry: Boolean get() = retry != null
}

@Composable
internal fun rememberInboxActions(): InboxActions {
    val scope = rememberCoroutineScope()
    return remember(scope) { InboxActions(scope) }
}

/** [name] is unique within the page and names what is loaded (its ids), so it is kept apart (028 FR-036). */
@Composable
internal fun <T> InboxLoad(
    name: String,
    actions: InboxActions,
    fetch: suspend () -> T,
    content: @Composable (T, reload: () -> Unit) -> Unit,
) {
    var value by rememberKept("inbox:$name") { mutableStateOf<T?>(null) }
    val reload: () -> Unit = { actions.run { value = fetch() } }
    LoadEffect("inbox:$name") { if (!actions.load { value = fetch() }) markFailed() }
    InboxFeedback(actions, if (value == null) reload else null)
    value?.let { content(it, reload) }
}

/** A refusal the inbox words itself, by its code and not by the title the server localised (005 FR-030). */
internal fun inboxProblemLabel(code: String): Int? = when (code) {
    "pupils_unconfirmed" -> R.string.inbox_publish_pupils_no_recipient
    else -> null
}

@Composable
internal fun InboxFeedback(actions: InboxActions, fallback: (() -> Unit)? = null) {
    if (actions.busy) CircularProgressIndicator(modifier = Modifier.padding(vertical = 8.dp))
    actions.error?.let { failure ->
        val problem = (failure as? ProblemException)?.problem
        val message = problem?.let { inboxProblemLabel(it.code) }?.let { stringResource(it) }
            ?: problem?.title
            ?: stringResource(R.string.inbox_request_failed)
        Text(message, color = LocalMbColors.current.absent)
        if (actions.canRetry || fallback != null) {
            InboxButton(R.string.sync_retry, onClick = { actions.retry(fallback) })
        }
    }
}

@Composable
internal fun InboxPage(
    @StringRes title: Int,
    modifier: Modifier = Modifier,
    back: (() -> Unit)? = null,
    /** False inside a sheet, which brings its own title and scroll. */
    framed: Boolean = true,
    // 040 behaviour notes: an item type's own title (e.g. «ملاحظة عن إلياس») in place of [title].
    titleText: String? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    if (!framed) {
        Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp), content = content)
        return
    }
    Column(modifier.fillMaxSize()) {
        // The page's header is the one header of the app (022 FR-001), not a full-width Back button.
        back?.let { MbTopBar(title = titleText ?: stringResource(title), onBack = it) }
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (back == null) {
                if (titleText != null) {
                    Text(titleText, style = LocalMbType.current.bodyStrong, color = LocalMbColors.current.fg, modifier = Modifier.semantics { heading() })
                } else {
                    InboxHeading(title)
                }
            }
            content()
        }
    }
}

@Composable
internal fun InboxHeading(@StringRes title: Int) {
    Text(
        stringResource(title),
        style = LocalMbType.current.bodyStrong,
        color = LocalMbColors.current.fg,
        modifier = Modifier.semantics { heading() },
    )
}

/** 050 FR-019, FR-022: the optional title, with the warning that it is read on lock screens. */
@Composable
internal fun InboxTitleField(value: String, enabled: Boolean, onChange: (String) -> Unit) {
    MbTextField(
        value, { onChange(it.take(120)) }, stringResource(R.string.item_title_label),
        help = stringResource(R.string.item_title_hint), enabled = enabled,
    )
}

@Composable
internal fun InboxText(text: String) {
    Text(text, style = LocalMbType.current.body, color = LocalMbColors.current.fg)
}

@Composable
internal fun InboxButton(@StringRes title: Int, enabled: Boolean = true, onClick: () -> Unit) {
    MbButton(
        stringResource(title), onClick, Modifier.fillMaxWidth(),
        variant = MbButtonVariant.Secondary, enabled = enabled,
    )
}

@Composable
internal fun InboxChoice(label: String, selected: Boolean, onClick: () -> Unit) {
    MbListRow(label, selected = selected, onClick = onClick)
}

@Composable
internal fun inboxDate(timestamp: String, zone: String): String {
    val locale = androidx.compose.ui.platform.LocalConfiguration.current.locales[0]
    val digits = com.manbitna.app.ui.LocalMbDigits.current
    return runCatching {
        digits.format(
            DateTimeFormatter.ofLocalizedDateTime(FormatStyle.MEDIUM, FormatStyle.SHORT)
                .withLocale(locale)
                .format(OffsetDateTime.parse(timestamp).atZoneSameInstant(ZoneId.of(zone))),
        )
    }.getOrDefault(timestamp)
}
