import Foundation

/// The fixture people of `tools/seed` (`seed fixtures --with-attendance`), as the UI tests sign in
/// to the non-demo devserver (`ios/scripts/devserver.sh fixtures <port>`): they type the email on the
/// sign-in screen and the one-time code that `DevOutbox` reads from the devserver's dev mailer, as
/// `tests/e2e/auth/support.ts` does for the browser.
enum FixturePerson: String, CaseIterable {
    /// Director of Sidr.
    case sidrDirector = "director@sidr.example.test"
    /// Teacher in Sidr, and guardian there (two memberships).
    case amina = "amina@example.test"
    /// Mother of Amine and Leila at Sidr (a guardian with two children), 002 fixtures.
    case fatima = "fatima.benali@example.test"
    /// Director of Nour.
    case nourDirector = "director@nour.example.test"
    /// Teacher in Nour, and a member of Sidr: one account in both schools.
    case yusuf = "yusuf@example.test"

    var email: String { rawValue }

    var school: String {
        switch self {
        case .sidrDirector, .amina, .fatima: "sidr"
        case .nourDirector, .yusuf: "nour"
        }
    }
}

/// The devserver's dev mailer (`GET /dev/outbox`).
enum DevOutbox {
    private struct Mail: Decodable {
        let to: String
        let text: String
    }

    /// Every six-digit code mailed to `email`, oldest first.
    static func codes(to email: String) async throws -> [String] {
        guard let origin = TestServer.origin else { throw OutboxError.noServer }
        let (data, response) = try await URLSession.shared.data(from: origin.appendingPathComponent("dev/outbox"))
        guard (response as? HTTPURLResponse)?.statusCode == 200 else { throw OutboxError.notADevserver }
        let regex = try Regex(#"\b(\d{6})\b"#)
        return try JSONDecoder().decode([Mail].self, from: data).compactMap { mail in
            guard mail.to == email, let hit = mail.text.firstMatch(of: regex) else { return nil }
            return hit.output[1].substring.map(String.init)
        }
    }

    /// The number of codes mailed to `email` so far: call it before asking for a code, then pass it to
    /// `code(to:after:)`.
    static func count(to email: String) async throws -> Int {
        try await codes(to: email).count
    }

    /// The newest code once more than `count` have been mailed to `email` (waits up to 5 s).
    static func code(to email: String, after count: Int) async throws -> String {
        for _ in 0..<50 {
            let all = try await codes(to: email)
            if all.count > count, let last = all.last { return last }
            try await Task.sleep(for: .milliseconds(100))
        }
        throw OutboxError.noCode(email)
    }

    enum OutboxError: Error, CustomStringConvertible {
        case noServer
        case notADevserver
        case noCode(String)

        var description: String {
            switch self {
            case .noServer: "MANBITNA_TEST_API_URL is not set"
            case .notADevserver: "GET /dev/outbox did not answer 200: the fixtures pass needs a non-demo devserver"
            case .noCode(let email): "no sign-in code mailed to \(email) within 5 s"
            }
        }
    }
}
