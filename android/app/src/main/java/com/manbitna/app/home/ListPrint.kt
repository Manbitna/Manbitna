package com.manbitna.app.home

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import com.manbitna.app.ui.failureText
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

/** What a list needs to print: the action, and the words of the failure when the last one did not work. */
internal class ListPrinter(val print: () -> Unit, val failure: String?)

/** Fetches the server's PDF and hands it to the system print service (046, 045). */
@Composable
internal fun rememberListPrint(job: String, fetch: suspend () -> ByteArray): ListPrinter {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var failed by remember { mutableStateOf<Throwable?>(null) }
    var busy by remember { mutableStateOf(false) }
    val print = {
        if (!busy) {
            busy = true
            failed = null
            scope.launch {
                try {
                    printPdf(context, job, fetch())
                } catch (cancelled: CancellationException) {
                    throw cancelled
                } catch (error: Exception) {
                    failed = error
                }
                busy = false
            }
        }
        Unit
    }
    return ListPrinter(print, failed?.let { failureText(it) })
}
