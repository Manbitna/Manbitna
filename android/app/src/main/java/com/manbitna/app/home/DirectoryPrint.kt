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
import java.io.FileOutputStream
import java.io.IOException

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
