package com.manbitna.app

import android.os.Looper
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.runComposeUiTest
import org.junit.Assert.assertFalse
import org.junit.FixMethodOrder
import org.junit.Test
import org.junit.runner.RunWith
import org.junit.runners.MethodSorters
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** A test that ends with a state write still queued does not stop Compose for the tests after it. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
@FixMethodOrder(MethodSorters.NAME_ASCENDING)
class DrainMainLooperTest {
    private val state = mutableIntStateOf(0)

    @OptIn(ExperimentalTestApi::class)
    @Test fun `1 ends with a state write still queued`() {
        runComposeUiTest { setContent {} }
        state.intValue++
    }

    @Test fun `2 a state write is still announced`() {
        state.intValue++
        shadowOf(Looper.getMainLooper()).idle()
        assertFalse(Snapshot.current.hasPendingChanges())
    }
}
