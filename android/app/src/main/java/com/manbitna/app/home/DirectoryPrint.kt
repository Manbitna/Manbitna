package com.manbitna.app.home

import android.content.Context
import android.print.PrintAttributes
import android.print.PrintManager
import android.webkit.WebView
import android.webkit.WebViewClient
import com.manbitna.app.api.DirectoryPrintApi

/** The web list a directory prints from; null for a page that is not a directory. */
internal fun directoryWebPath(page: SchoolPage): String? = when (page) {
    SchoolPage.Students -> "students"
    SchoolPage.Staff -> "office/staff"
    SchoolPage.Employees -> "admin/employees"
    else -> null
}

/** The printable document of a directory page, fetched with the sign-in token (018 FR-007). */
internal suspend fun directoryDocument(api: DirectoryPrintApi, page: SchoolPage): String = when (page) {
    SchoolPage.Students -> api.students()
    SchoolPage.Employees -> api.staff("employees")
    else -> api.staff("teachers")
}

/**
 * Hands [html] to the system print sheet (print, save as PDF, share). The WebView only renders the document, so
 * it loads no network page and keeps a reference until the job is queued.
 */
internal fun printHtml(context: Context, jobName: String, html: String) {
    val web = WebView(context)
    web.settings.javaScriptEnabled = false
    web.webViewClient = object : WebViewClient() {
        override fun onPageFinished(view: WebView, url: String?) {
            val manager = context.getSystemService(Context.PRINT_SERVICE) as PrintManager
            manager.print(jobName, view.createPrintDocumentAdapter(jobName), PrintAttributes.Builder().build())
        }
    }
    web.loadDataWithBaseURL(null, html, "text/html", "UTF-8", null)
}
