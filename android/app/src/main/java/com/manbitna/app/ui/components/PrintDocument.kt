package com.manbitna.app.ui.components

import android.content.Context
import android.print.PrintAttributes
import android.print.PrintManager
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import com.manbitna.app.R

/**
 * #32 Printable document · مستند للطباعة (009 T080).
 * Opens the server-rendered web document (receipt, statement, month-end summary) in the
 * Android system print dialog via PrintManager, keeping one HTML print stylesheet.
 */
object PrintDocument {
    fun printUrl(
        context: Context,
        url: String,
        jobName: String,
        headers: Map<String, String> = emptyMap(),
        mediaSize: PrintAttributes.MediaSize = PrintAttributes.MediaSize.ISO_A4,
    ) {
        val webView = WebView(context).apply {
            settings.javaScriptEnabled = false
            settings.allowFileAccess = false
            settings.allowContentAccess = false
        }
        webView.webViewClient = object : WebViewClient() {
            override fun onPageFinished(view: WebView, loadedUrl: String) {
                val manager = context.getSystemService(Context.PRINT_SERVICE) as? PrintManager ?: return
                val adapter = view.createPrintDocumentAdapter(jobName)
                val attrs = PrintAttributes.Builder()
                    .setMediaSize(mediaSize)
                    .setColorMode(PrintAttributes.COLOR_MODE_MONOCHROME)
                    .build()
                manager.print(jobName, adapter, attrs)
            }
        }
        webView.loadUrl(url, headers)
    }

    fun printHtml(
        context: Context,
        html: String,
        baseUrl: String,
        jobName: String,
        mediaSize: PrintAttributes.MediaSize = PrintAttributes.MediaSize.ISO_A4,
    ) {
        val webView = WebView(context).apply {
            settings.javaScriptEnabled = false
            settings.allowFileAccess = false
            settings.allowContentAccess = false
        }
        webView.webViewClient = object : WebViewClient() {
            override fun onPageFinished(view: WebView, loadedUrl: String) {
                val manager = context.getSystemService(Context.PRINT_SERVICE) as? PrintManager ?: return
                val adapter = view.createPrintDocumentAdapter(jobName)
                val attrs = PrintAttributes.Builder()
                    .setMediaSize(mediaSize)
                    .setColorMode(PrintAttributes.COLOR_MODE_MONOCHROME)
                    .build()
                manager.print(jobName, adapter, attrs)
            }
        }
        webView.loadDataWithBaseURL(baseUrl, html, "text/html", "UTF-8", null)
    }
}

/** Composable entry point for #32 Printable document on Android. */
@Composable
fun MbPrintDocumentButton(
    documentUrl: String,
    jobName: String,
    modifier: Modifier = Modifier,
    label: String = "طباعة المستند",
    headers: Map<String, String> = emptyMap(),
    mediaSize: PrintAttributes.MediaSize = PrintAttributes.MediaSize.ISO_A4,
) {
    val context = LocalContext.current
    MbButton(
        text = label,
        onClick = {
            PrintDocument.printUrl(
                context = context,
                url = documentUrl,
                jobName = jobName,
                headers = headers,
                mediaSize = mediaSize,
            )
        },
        variant = MbButtonVariant.Secondary,
        icon = R.drawable.ic_printer,
        modifier = modifier,
    )
}
