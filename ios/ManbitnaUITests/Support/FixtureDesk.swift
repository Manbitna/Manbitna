import Foundation

/// The school desk, reached through the school's API from the test runner: the 002 fixtures leave every guardian
/// link unverified, and a notice only reaches the guardians of verified links (005 audience), so a journey in which
/// a guardian receives a notice has the desk verify that guardian first, as the school office would.
enum FixtureDesk {
    /// Sidr's desk administrator (tools/seed `SIDR_DESK_EMAIL`) and her membership (`ids::MEMBERSHIP_SIDR_DESK`).
    private static let deskEmail = "desk@sidr.example.test"
    private static let deskMembership = "01930000-0000-7000-8000-000000090014"
    /// Fatima Benali's guardian record (`ids::GUARDIAN_FATIMA`).
    static let fatimaGuardian = "01930000-0000-7000-8000-000000090031"

    struct DeskError: Error, CustomStringConvertible {
        let description: String
    }

    /// Records the desk verification of a guardian of Sidr: identity and every current link (FR-008).
    static func verifyGuardianOfSidr(_ guardianId: String) async throws {
        guard let api = TestServer.apiURL else { throw DeskError(description: "MANBITNA_TEST_API_URL is not set") }
        let before = try await DevOutbox.count(to: deskEmail)
        _ = try await send(api, "auth/code/request", token: nil, body: ["email": deskEmail])
        let code = try await DevOutbox.code(to: deskEmail, after: before)
        let session = try await send(
            api, "auth/code/verify", token: nil, body: ["email": deskEmail, "code": code, "device_label": "ui-tests"]
        )
        guard let token = session["token"] as? String else { throw DeskError(description: "no session token for the desk") }
        _ = try await send(
            api, "m/\(deskMembership)/guardians/\(guardianId)/verify", token: token,
            body: ["document": "id_card", "verify_number": false]
        )
    }

    private static func send(_ api: URL, _ path: String, token: String?, body: [String: Any]) async throws -> [String: Any] {
        var request = URLRequest(url: api.appendingPathComponent(path))
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "content-type")
        request.setValue(UUID().uuidString.lowercased(), forHTTPHeaderField: "Idempotency-Key")
        if let token { request.setValue("Bearer \(token)", forHTTPHeaderField: "authorization") }
        request.httpBody = try JSONSerialization.data(withJSONObject: body)
        let (data, response) = try await URLSession.shared.data(for: request)
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        guard (200..<300).contains(status) else {
            throw DeskError(description: "POST \(path) answered \(status): \(String(decoding: data.prefix(300), as: UTF8.self))")
        }
        return (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] ?? [:]
    }
}
