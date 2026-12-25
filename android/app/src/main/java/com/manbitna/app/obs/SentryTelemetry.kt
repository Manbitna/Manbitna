package com.manbitna.app.obs

import android.content.Context
import io.sentry.Breadcrumb
import io.sentry.Sentry
import io.sentry.SentryLevel
import io.sentry.android.core.SentryAndroid
import io.sentry.protocol.User

/** Sentry on the phone. Automatic collection is off except crashes, ANR and session health (FR-011, FR-015). */
class SentryTelemetry(context: Context, dsn: String, release: String) : Telemetry {
    init {
        SentryAndroid.init(context) { o ->
            o.dsn = dsn
            o.release = release
            o.isSendDefaultPii = false
            o.maxBreadcrumbs = 50
            o.tracesSampleRate = null
            o.isEnableUserInteractionBreadcrumbs = false
            o.isEnableUserInteractionTracing = false
            o.isEnableActivityLifecycleBreadcrumbs = false
            o.isEnableAppLifecycleBreadcrumbs = false
            o.isEnableSystemEventBreadcrumbs = false
            o.isEnableAppComponentBreadcrumbs = false
            o.isEnableNetworkEventBreadcrumbs = false
            o.isAttachScreenshot = false
            o.isAttachViewHierarchy = false
            o.isAnrEnabled = true
            o.isEnableAutoSessionTracking = true
            o.setBeforeSend { event, _ -> TelemetryScrub.event(event) }
            o.setBeforeBreadcrumb { crumb, _ -> TelemetryScrub.breadcrumb(crumb) }
        }
    }

    override fun breadcrumb(category: String, data: Map<String, String>) {
        Sentry.addBreadcrumb(Breadcrumb().also { b ->
            b.category = category
            b.level = SentryLevel.INFO
            data.forEach { (k, v) -> b.setData(k, v) }
        })
    }

    override fun captureError(error: Throwable, requestId: String?, clientRequestId: String?) {
        Sentry.captureException(error) { scope ->
            requestId?.let { scope.setTag("request_id", it) }
            clientRequestId?.let { scope.setTag("client_request_id", it) }
        }
    }

    override fun setScope(school: String, role: String, membership: String, account: String?, email: String?) {
        Sentry.setTag("school", school)
        Sentry.setTag("role", role)
        Sentry.setTag("membership", membership)
        Sentry.setUser(User().also { it.id = account; it.email = email })
    }

    override fun clearScope() {
        Sentry.configureScope { it.clear() }
    }
}
