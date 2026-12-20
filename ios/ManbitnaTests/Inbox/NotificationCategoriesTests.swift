import Foundation
import Testing
@testable import Manbitna

@Suite(.serialized) struct NotificationCategoriesTests {
    final class Transport: URLProtocol, @unchecked Sendable {
        nonisolated(unsafe) static var requests: [URLRequest] = []
        override class func canInit(with request: URLRequest) -> Bool { true }
        override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
        override func startLoading() {
            Self.requests.append(request)
            let response = HTTPURLResponse(url: request.url!, statusCode: 200, httpVersion: nil,
                                           headerFields: ["Content-Type": "application/json"])!
            client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            client?.urlProtocol(self, didLoad: Data(#"{"categories":[{"category":"essential_notices","mandatory":true,"enabled":true}]}"#.utf8))
            client?.urlProtocolDidFinishLoading(self)
        }
        override func stopLoading() {}
    }
    struct Credentials: APICredentials {
        func bearerToken() async -> String? { "fictional-token" }
        func language() async -> String? { "ar" }
        func sessionRejected() async {}
    }

    @Test func categoriesUseAuthenticatedMembershipAndRetryKey() async throws {
        Transport.requests = []
        let configuration = URLSessionConfiguration.ephemeral
        configuration.protocolClasses = [Transport.self]
        let api = API(baseURL: URL(string: "https://example.test/api/v1")!, credentials: Credentials(),
                      session: URLSession(configuration: configuration))
        let membership = "0190a000-0000-7000-8000-000000000001"
        let key = "0190a000-0000-7000-8000-000000000002"
        let categories = try await api.notificationCategories(membershipId: membership)
        _ = try await api.notificationCategories(membershipId: membership, change: ("school_notices", false, key))
        #expect(categories.first?.mandatory == true)
        #expect(Transport.requests.map { $0.url?.path } == Array(repeating: "/api/v1/m/\(membership)/notification-preferences", count: 2))
        #expect(Transport.requests.last?.value(forHTTPHeaderField: "Idempotency-Key") == key)
        #expect(Transport.requests.allSatisfy { $0.value(forHTTPHeaderField: "Authorization") == "Bearer fictional-token" })
    }
}
