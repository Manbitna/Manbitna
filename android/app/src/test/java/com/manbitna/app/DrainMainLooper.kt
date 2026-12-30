package com.manbitna.app

import android.os.Looper
import org.robolectric.Shadows.shadowOf
import org.robolectric.internal.ShadowProvider

/**
 * Runs what is still queued on the main thread before Robolectric throws the queue away between two tests.
 *
 * Compose keeps one main-thread dispatcher for the whole JVM and remembers that it has posted a message. If that
 * message is thrown away, it never posts again: state written outside a composition is announced to nobody, and a later
 * test waits a minute for Compose to get idle. A device never drops the messages of a living process.
 *
 * Robolectric loads it from META-INF/services and resets it before its own shadows (test classes come first on the
 * class path); `DrainMainLooperTest` fails if that order changes.
 */
class DrainMainLooper : ShadowProvider {
    override fun reset() = shadowOf(Looper.getMainLooper()).idle()

    override fun getProvidedPackageNames() = emptyArray<String>()

    override fun getShadows() = emptyList<Map.Entry<String, String>>()
}
