package com.manbitna.app.obs

import android.app.Activity
import android.os.Bundle
import android.widget.Button
import android.widget.LinearLayout

/** Debug-only entry: `adb shell am start -n com.manbitna.app/.obs.TestReportsActivity`. */
class TestReportsActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            addView(Button(context).apply { text = "Test error"; setOnClickListener { TestReports.error() } })
            addView(Button(context).apply { text = "Test crash"; setOnClickListener { TestReports.crash() } })
        })
    }
}
