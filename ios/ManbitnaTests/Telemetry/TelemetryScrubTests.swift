import Foundation
import HTTPTypes
import Sentry
import Testing
@testable import Manbitna

/// 032 FR-013: a marker planted in every place free text could ride must not survive the scrubber.
struct TelemetryScrubTests {
    private static let marker = "ZZ-MARKER-FICTIONAL-PUPIL-NAME"

    private func plantedEvent() -> Event {
        let event = Event(level: .error)
        let exception = Exception(value: Self.marker, type: "APIProblem")
        exception.stacktrace = nil
        event.exceptions = [exception]
        event.message = SentryMessage(formatted: Self.marker)
        event.request = {
            let r = SentryRequest()
            r.url = "https://school.example/api/v1/students/\(Self.marker)"
            r.bodySize = 1
            return r
        }()
        let user = User()
        user.email = "someone@example.test"
        user.userId = "account-1"
        user.username = Self.marker
        user.ipAddress = Self.marker
        user.data = ["name": Self.marker]
        event.user = user
        event.extra = ["note": Self.marker]
        event.tags = ["school": "s1", "role": "teacher", "request_id": "r1", "client_request_id": "c1", "free": Self.marker]
        let ours = Breadcrumb(level: .info, category: "action")
        ours.message = "register_save"
        ours.data = ["url": "https://school.example/\(Self.marker)", "name": Self.marker]
        let http = Breadcrumb(level: .info, category: "http")
        http.message = Self.marker
        event.breadcrumbs = [ours, http]
        return event
    }

    @Test func markerNeverSurvivesAnywhereInTheEvent() throws {
        let scrubbed = try #require(TelemetryScrubber.scrub(plantedEvent()))
        let json = try JSONSerialization.data(withJSONObject: scrubbed.serialize())
        #expect(!String(decoding: json, as: UTF8.self).contains(Self.marker))
    }

    @Test func keepsExceptionClassOurTagsAndOurBreadcrumbsOnly() throws {
        let scrubbed = try #require(TelemetryScrubber.scrub(plantedEvent()))
        #expect(scrubbed.exceptions?.first?.type == "APIProblem")
        #expect(scrubbed.exceptions?.first?.value == "")
        #expect(scrubbed.user?.userId == "account-1")
        #expect(scrubbed.user?.email == "someone@example.test")
        #expect(scrubbed.user?.username == nil)
        #expect(scrubbed.request == nil)
        #expect(Set(scrubbed.tags?.keys ?? [:].keys) == ["school", "role", "request_id", "client_request_id"])
        #expect(scrubbed.breadcrumbs?.map(\.category) == ["action"])
        #expect(scrubbed.breadcrumbs?.first?.data == nil)
        #expect(scrubbed.breadcrumbs?.first?.message == "register_save")
    }

    @Test func breadcrumbOutsideOurCategoriesIsDropped() {
        let crumb = Breadcrumb(level: .info, category: "navigation")
        #expect(TelemetryScrubber.scrub(crumb) == nil)
    }

    /// 032 FR-014: the middleware sends the client id and the problem carries both ids.
    @Test func middlewareSendsClientRequestIdAndKeepsBothIdsOnTheProblem() async throws {
        let credentials = SessionCredentials()
        let middleware = ManbitnaMiddleware(credentials: credentials)
        let request = HTTPRequest(method: .get, scheme: nil, authority: nil, path: "/x")
        let sent = SentID()
        do {
            _ = try await middleware.intercept(request, body: nil, baseURL: URL(string: "http://localhost/api/v1")!, operationID: "op") {
                request, _, _ in
                sent.value = request.headerFields[.clientRequestID]
                var fields = HTTPFields()
                fields[.requestID] = "server-req-1"
                return (HTTPResponse(status: .internalServerError, headerFields: fields), nil)
            }
            Issue.record("a 500 must throw")
        } catch let problem as APIProblem {
            #expect(UUID(uuidString: sent.value ?? "") != nil)
            #expect(problem.clientRequestId == sent.value)
            #expect(problem.requestId == "server-req-1")
        }
    }
}

private final class SentID: @unchecked Sendable { var value: String? }
