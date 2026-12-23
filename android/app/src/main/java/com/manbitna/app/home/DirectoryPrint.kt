package com.manbitna.app.home

import android.content.Context
import android.os.Bundle
import android.os.CancellationSignal
import android.os.ParcelFileDescriptor
import android.print.PageRange
import android.print.PrintAttributes
import android.print.PrintDocumentAdapter
import android.print.PrintDocumentInfo
import android.print.PrintManager
import androidx.compose.runtime.compositionLocalOf
import com.manbitna.app.api.DirectoryPrintApi
import com.manbitna.app.api.PrintFilters
import java.io.FileOutputStream
import java.io.IOException

/** The web list a directory prints from; null for a page that is not a directory. */
internal fun directoryWebPath(page: SchoolPage): String? = when (page) {
    SchoolPage.Students -> "students"
    SchoolPage.Staff -> "office/staff"
    SchoolPage.Employees -> "admin/employees"
    else -> null
}

/** The printable document of a directory page, fetched with the sign-in token (018 FR-007). */
internal suspend fun directoryDocument(api: DirectoryPrintApi, page: SchoolPage, filters: PrintFilters): ByteArray = when (page) {
    SchoolPage.Students -> api.students(filters)
    SchoolPage.Employees -> api.staff("employees", filters)
    else -> api.staff("teachers", filters)
}

/** The filters of the directory on screen; the list writes them, the print action reads them. */
val LocalPrintFilters = compositionLocalOf { PrintFilters() }

/** Hands the server's PDF to the system print sheet (print, save, share). Nothing is kept on the phone. */
internal fun printPdf(context: Context, jobName: String, pdf: ByteArray) {
    val adapter = object : PrintDocumentAdapter() {
        override fun onLayout(old: PrintAttributes?, new: PrintAttributes, cancel: CancellationSignal, callback: LayoutResultCallback, extras: Bundle?) {
            val info = PrintDocumentInfo.Builder("$jobName.pdf").setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).build()
            if (cancel.isCanceled) callback.onLayoutCancelled() else callback.onLayoutFinished(info, old != new)
        }

        override fun onWrite(pages: Array<out PageRange>, destination: ParcelFileDescriptor, cancel: CancellationSignal, callback: WriteResultCallback) {
            try {
                FileOutputStream(destination.fileDescriptor).use { it.write(pdf) }
                callback.onWriteFinished(arrayOf(PageRange.ALL_PAGES))
            } catch (e: IOException) {
                callback.onWriteFailed(null)
            }
        }
    }
    (context.getSystemService(Context.PRINT_SERVICE) as PrintManager).print(jobName, adapter, null)
}
