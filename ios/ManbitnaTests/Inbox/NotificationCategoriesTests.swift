import Foundation
import Testing
@testable import Manbitna

@Suite(.serialized) struct NotificationCategoriesTests {
    final class Transport: URLProtocol, @unchecked Sendable {
        nonisolated(unsafe) static var requests: [URLRequest] = []
        nonisolated(unsafe) static var bodies: [String] = []
        override class func canInit(with request: URLRequest) -> Bool { true }
        override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
        override func startLoading() {
            Self.requests.append(request)
            if let stream = request.httpBodyStream {
                stream.open()
                var buffer = [UInt8](repeating: 0, count: 4096)
                let count = stream.read(&buffer, maxLength: buffer.count)
                Self.bodies.append(String(decoding: buffer.prefix(max(count, 0)), as: UTF8.self))
                stream.close()
            }
            let response = HTTPURLResponse(url: request.url!, statusCode: 200, httpVersion: nil,
                                           headerFields: ["Content-Type": "application/json"])!
            client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            client?.urlProtocol(self, didLoad: Data(#"{"categories":[{"category":"essential_notices","mandatory":true,"enabled":true,"emailEnabled":false}],"emailAvailable":true}"#.utf8))
            client?.urlProtocolDidFinishLoading(self)
        }
        override func stopLoading() {}
    }
    struct Credentials: APICredentials {
        func bearerToken() async -> String? { "fictional-token" }
        func language() async -> String? { "ar" }
        func sessionRejected() async {}
    }

    /// 009 / 037 FR-002: 4-state switch track tokens (locked-on muted main, locked-off sunken, on main, off lineStrong).
    @Test func aLockedSwitchThatIsOnKeepsTheSchoolsColour() {
        let colors = MbTheme.fallback.colors
        #expect(mbSwitchTrack(on: true, enabled: false, colors) == colors.main.opacity(0.5))
        #expect(mbSwitchTrack(on: false, enabled: false, colors) == colors.neutrals.sunken)
        #expect(mbSwitchTrack(on: true, enabled: true, colors) == colors.main.opacity(1))
        #expect(mbSwitchTrack(on: false, enabled: true, colors) == colors.neutrals.lineStrong)
    }

    /// 050 amendment: optimistic toggle updates immediately and rolls back only the failed switch.
    @Test @MainActor func optimisticToggleUpdatesImmediatelyAndRevertsOnFailure() async {
        final class StubService: NotificationCategoryService, @unchecked Sendable {
            func categories() async throws(APIError) -> NotificationCategories {
                NotificationCategories(
                    categories: [
                        NotificationCategory(id: "school_notices", mandatory: false, enabled: false, emailEnabled: false),
                        NotificationCategory(id: "messages", mandatory: false, enabled: true, emailEnabled: false),
                    ],
                    emailAvailable: true
                )
            }
            func set(category: String, channel: NotificationChannel, enabled: Bool, key: String) async throws(APIError) {
                if category == "school_notices" { throw .transport(.unrecognized) }
            }
        }
        let model = OptionalAlertsModel(service: StubService())
        try? await model.load()
        var failures = 0
        model.optimisticSet(category: "school_notices", channel: .push, enabled: true, key: "k1") { _ in failures += 1 }
        model.optimisticSet(category: "messages", channel: .email, enabled: true, key: "k2") { _ in failures += 1 }
        #expect(model.categories?.first { $0.id == "school_notices" }?.enabled == true)
        #expect(model.categories?.first { $0.id == "messages" }?.emailEnabled == true)
        for _ in 0..<100 where failures == 0 {
            try? await Task.sleep(for: .milliseconds(20))
        }
        try? await Task.sleep(for: .milliseconds(50))
        #expect(model.categories?.first { $0.id == "school_notices" }?.enabled == false)
        #expect(model.categories?.first { $0.id == "messages" }?.emailEnabled == true)
        #expect(failures == 1)
    }

    @Test func categoriesUseAuthenticatedMembershipAndRetryKey() async throws {
        Transport.requests = []
        Transport.bodies = []
        let configuration = URLSessionConfiguration.ephemeral
        configuration.protocolClasses = [Transport.self]
        let api = API(baseURL: URL(string: "https://example.test/api/v1")!, credentials: Credentials(),
                      session: URLSession(configuration: configuration))
        let membership = "0190a000-0000-7000-8000-000000000001"
        let key = "0190a000-0000-7000-8000-000000000002"
        let categories = try await api.notificationCategories(membershipId: membership)
        _ = try await api.notificationCategories(membershipId: membership, change: ("school_notices", .email, true, key))
        #expect(categories.categories.first?.mandatory == true)
        #expect(categories.categories.first?.emailEnabled == false && categories.emailAvailable)
        #expect(Transport.requests.map { $0.url?.path } == Array(repeating: "/api/v1/m/\(membership)/notification-preferences", count: 2))
        #expect(Transport.requests.last?.value(forHTTPHeaderField: "Idempotency-Key") == key)
        let sent = try JSONSerialization.jsonObject(with: Data((Transport.bodies.last ?? "").utf8)) as? [String: Any]
        #expect(sent?["channel"] as? String == "email")
        #expect(Transport.requests.allSatisfy { $0.value(forHTTPHeaderField: "Authorization") == "Bearer fictional-token" })
    }
}
