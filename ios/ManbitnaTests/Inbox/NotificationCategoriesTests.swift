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

    /// 037 FR-002: a mandatory switch is locked and still reads as on.
    @Test func aLockedSwitchThatIsOnKeepsTheSchoolsColour() {
        let colors = MbTheme.fallback.colors
        #expect(mbSwitchTrack(on: true, enabled: false, colors) == colors.main.opacity(0.5))
        #expect(mbSwitchTrack(on: false, enabled: false, colors) == colors.line)
        #expect(mbSwitchTrack(on: true, enabled: true, colors) == colors.main.opacity(1))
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
