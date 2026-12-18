import Foundation
import Sentry

/// Sentry behind `Telemetry` (032 R13). Off: screenshots, view hierarchy, user-interaction, network and
/// automatic breadcrumbs, tracing, profiling, replay, default PII. On: crash reports, app-hang detection
/// and session tracking. Android twin: `obs/SentryTelemetry.kt`.
final class SentryTelemetry: Telemetry {
    init(dsn: String, release: String) {
        SentrySDK.start { options in
            options.dsn = dsn
            options.releaseName = release
            options.sendDefaultPii = false
            options.attachScreenshot = false
            options.attachViewHierarchy = false
            options.enableUserInteractionTracing = false
            options.enableNetworkBreadcrumbs = false
            options.enableNetworkTracking = false
            options.enableCaptureFailedRequests = false
            options.enableAutoBreadcrumbTracking = false
            options.enableAutoPerformanceTracing = false
            options.tracesSampleRate = 0
            options.enableAppHangTracking = true
            options.enableAutoSessionTracking = true
            options.maxBreadcrumbs = 50
            options.beforeSend = { TelemetryScrubber.scrub($0) }
            options.beforeBreadcrumb = { TelemetryScrubber.scrub($0) }
        }
    }

    func screen(_ name: String) { crumb("screen", name) }
    func action(_ name: String) { crumb("action", name) }
    func api(operation: String, status: Int) { crumb("api", "\(operation) \(status)") }

    func setScope(school: String?, role: String?) {
        SentrySDK.configureScope { scope in
            if let school { scope.setTag(value: school, key: "school") } else { scope.removeTag(key: "school") }
            if let role { scope.setTag(value: role, key: "role") } else { scope.removeTag(key: "role") }
            // A different person or school starts a clean trail (032 edge case).
            scope.clearBreadcrumbs()
        }
    }

    func capture(_ error: any Error, requestId: String?, clientRequestId: String?) {
        SentrySDK.capture(error: error) { scope in
            if let requestId { scope.setTag(value: requestId, key: "request_id") }
            if let clientRequestId { scope.setTag(value: clientRequestId, key: "client_request_id") }
        }
    }

    private func crumb(_ category: String, _ message: String) {
        let crumb = Breadcrumb(level: .info, category: category)
        crumb.message = message
        SentrySDK.addBreadcrumb(crumb)
    }
}

/// What may leave the phone (032 data-model "Scrubber lists"). Everything not listed is dropped, so a new
/// field has to be added here on purpose.
enum TelemetryScrubber {
    static let breadcrumbCategories: Set<String> = ["screen", "action", "api"]
    static let tagKeys: Set<String> = ["school", "role", "request_id", "client_request_id"]

    /// Keeps the exception class and stack; removes message text, request, user, extras, free-form
    /// context and every breadcrumb that is not ours.
    static func scrub(_ event: Event) -> Event? {
        event.exceptions?.forEach { $0.value = "" }
        event.message = nil
        event.request = nil
        event.user = nil
        event.extra = nil
        event.serverName = nil
        event.tags = event.tags?.filter { tagKeys.contains($0.key) }
        event.breadcrumbs = event.breadcrumbs?.compactMap { scrub($0) }
        return event
    }

    /// Ours only, and only the name: no data dictionary, no URL.
    static func scrub(_ crumb: Breadcrumb) -> Breadcrumb? {
        guard breadcrumbCategories.contains(crumb.category) else { return nil }
        crumb.data = nil
        crumb.type = nil
        return crumb
    }
}
