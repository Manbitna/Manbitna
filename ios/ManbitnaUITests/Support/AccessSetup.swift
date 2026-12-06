import Foundation
import XCTest

/// The fixture people and rows the access tests name (`tools/seed`, `seed fixtures --with-attendance`). Ids are
/// the seed's fixed ones; every person and name is fictional.
enum AccessFixtures {
    static let sidrDirector = "director@sidr.example.test"
    static let nourDirector = "director@nour.example.test"
    /// Teacher and guardian at Sidr (two memberships).
    static let amina = "amina@example.test"
    /// Administrator at Sidr and teacher at Nour: one account in both schools.
    static let yusuf = "yusuf@example.test"
    /// Father of أمين and his payer; not a guardian of أمين's half-sister ليلى.
    static let karim = "karim.benali@example.test"
    /// Mother of أمين (not his payer) and of ليلى (her payer).
    static let fatima = "fatima.benali@example.test"
    /// أمين's grandmother: her guardian link ended last month.
    static let khadija = "khadija@sidr.example.test"
    /// 003's morning teacher, free for cover at 08:00.
    static let khaled = "khaled@sidr.example.test"

    static let sidrDirectorMembership = "01930000-0000-7000-8000-000000003001"
    static let aminaTeacherMembership = "01930000-0000-7000-8000-000000003002"
    static let aminaGuardianMembership = "01930000-0000-7000-8000-000000003003"
    static let nourDirectorMembership = "01930000-0000-7000-8000-000000003011"
    static let yusufNourMembership = "01930000-0000-7000-8000-000000003012"

    static let studentAmine = "01930000-0000-7000-8000-000000090041"
    static let studentLeila = "01930000-0000-7000-8000-000000090043"
    static let studentSalma = "01930000-0000-7000-8000-000000090045"
    static let studentNourFirst = "01930000-0000-7000-8000-000000090061"

    static let staffKhaled = "01930000-0000-7000-8000-0000000b0013"
    /// هالة, Sidr's second teacher: «الثانية ب» at 08:00, Sunday to Thursday.
    static let staffHala = "01930000-0000-7000-8000-0000000c0001"

    static let nameAmine = "أمين بن علي"
    static let nameLeila = "ليلى سعدي"
    static let nameSalma = "سلمى بوزيد"
    static let sidrName = "مدرسة السدر"
    static let nourName = "مدرسة النور"
}

/// What the devserver answered: the status and the decoded JSON body (nil when there is none).
struct DevAnswer: Sendable {
    let status: Int
    let data: Data

    var object: [String: Any] { (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] ?? [:] }
    var array: [[String: Any]] { (try? JSONSerialization.jsonObject(with: data)) as? [[String: Any]] ?? [] }
    var code: String? { object["code"] as? String }
    var text: String { String(decoding: data, as: UTF8.self) }
}

/// A person signed in to the devserver through the real API (001 code request, the code read from the dev
/// mailer, code verify), to set up what the fixtures do not hold and to ask the school directly what it
/// answers. Setup goes through the product's own operations as an office person; nothing is written to the
/// database.
struct DevPerson: Sendable {
    let email: String
    let token: String
    /// `(membership id, role, school slug)` of every membership the sign-in returned.
    let memberships: [Membership]

    struct Membership: Sendable {
        let id: String
        let role: String
        let schoolSlug: String
    }

    /// Signs in once per test run and reuses the session: the school mails at most three codes to one address in
    /// 15 minutes (0007 `app.request_sign_in_code`), and the app's own sign-in needs one of them.
    static func signIn(_ email: String) async throws -> DevPerson {
        if let known = await DevSessions.shared.person(email) { return known }
        let person = try await freshSignIn(email)
        await DevSessions.shared.keep(person)
        return person
    }

    private static func freshSignIn(_ email: String) async throws -> DevPerson {
        let before = try await DevOutbox.count(to: email)
        let request = try await DevAPI.send("POST", "auth/code/request", body: ["email": email])
        guard request.status == 202 else { throw DevAPI.Failure.unexpected("code request for \(email)", request) }
        let code = try await DevOutbox.code(to: email, after: before)
        let verify = try await DevAPI.send("POST", "auth/code/verify", body: ["email": email, "code": code])
        guard verify.status == 200, let token = verify.object["token"] as? String else {
            throw DevAPI.Failure.unexpected("code verify for \(email)", verify)
        }
        let rows = verify.object["memberships"] as? [[String: Any]] ?? []
        let memberships = rows.compactMap { row -> Membership? in
            guard let id = row["membership_id"] as? String, let role = row["role"] as? String else { return nil }
            let slug = (row["school"] as? [String: Any])?["slug"] as? String ?? ""
            return Membership(id: id, role: role, schoolSlug: slug)
        }
        return DevPerson(email: email, token: token, memberships: memberships)
    }

    func get(_ path: String) async throws -> DevAnswer {
        try await DevAPI.send("GET", path, token: token)
    }

    /// The memberships the school says this account holds now (`GET /me`).
    func heldMemberships() async throws -> [String] {
        let me = try await get("me")
        return (me.object["memberships"] as? [[String: Any]] ?? []).compactMap { $0["membership_id"] as? String }
    }

    func send(_ method: String, _ path: String, _ body: [String: Any], idempotent: Bool = false) async throws -> DevAnswer {
        try await DevAPI.send(method, path, token: token, body: body, idempotent: idempotent)
    }
}

/// The API sessions of this test run, by email.
actor DevSessions {
    static let shared = DevSessions()
    private var people: [String: DevPerson] = [:]

    func person(_ email: String) -> DevPerson? { people[email] }
    func keep(_ person: DevPerson) { people[person.email] = person }
}

/// Plain HTTP to the devserver's API (`MANBITNA_TEST_API_URL`).
enum DevAPI {
    enum Failure: Error, CustomStringConvertible {
        case noServer
        case unexpected(String, DevAnswer)

        var description: String {
            switch self {
            case .noServer: "MANBITNA_TEST_API_URL is not set"
            case .unexpected(let what, let answer): "\(what): HTTP \(answer.status) \(answer.text.prefix(400))"
            }
        }
    }

    static func send(
        _ method: String, _ path: String, token: String? = nil, body: [String: Any]? = nil, idempotent: Bool = false
    ) async throws -> DevAnswer {
        guard let base = TestServer.apiURL, let url = URL(string: base.absoluteString + "/" + path) else { throw Failure.noServer }
        var request = URLRequest(url: url)
        request.httpMethod = method
        request.timeoutInterval = 30
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        if let token { request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization") }
        if idempotent { request.setValue(UUID().uuidString.lowercased(), forHTTPHeaderField: "Idempotency-Key") }
        if let body {
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            request.httpBody = try JSONSerialization.data(withJSONObject: body)
        }
        let (data, response) = try await URLSession.shared.data(for: request)
        return DevAnswer(status: (response as? HTTPURLResponse)?.statusCode ?? 0, data: data)
    }
}

/// The situations the fixtures do not hold, made through the school's own API as an office person.
enum AccessSetup {
    /// Today's date in a school's time zone, `YYYY-MM-DD`.
    static func today(in timeZone: String) -> String {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: timeZone) ?? .current
        let c = calendar.dateComponents([.year, .month, .day], from: Date())
        return String(format: "%04d-%02d-%02d", c.year ?? 0, c.month ?? 0, c.day ?? 0)
    }

    // MARK: Cover (004 US2)

    struct Cover: Sendable {
        let absenceId: String
        let sessionId: String
        let groupLabel: String
        let decisionId: String
    }

    /// Sidr's director records هالة absent today and assigns خالد to cover her 08:00 session of «الثانية ب».
    /// Re-runnable: an absence already recorded today is reused and the current decision superseded. Nil when
    /// هالة has no session today (Friday and Saturday are Sidr's weekend).
    static func coverHalaWithKhaled(office: DevPerson) async throws -> Cover? {
        let m = "m/\(AccessFixtures.sidrDirectorMembership)"
        let day = today(in: "Africa/Algiers")
        var absence = try await office.send("POST", "\(m)/absences", [
            "staff_id": AccessFixtures.staffHala,
            "starts_at": "\(day)T00:00:00+01:00", "ends_at": "\(day)T23:59:00+01:00",
            "late_reason": "اختبار الوصول (017 T060)",
        ])
        if absence.status != 201 {
            // Recorded by an earlier run: find today's in the office list.
            let list = try await office.get("\(m)/absences?staff_id=\(AccessFixtures.staffHala)")
            var found: DevAnswer?
            for item in list.object["items"] as? [[String: Any]] ?? [] {
                guard let id = item["id"] as? String, ["reported", "confirmed"].contains(item["status"] as? String ?? "") else { continue }
                let candidate = try await office.get("\(m)/absences/\(id)")
                let days = (candidate.object["affected_sessions"] as? [[String: Any]] ?? [])
                    .compactMap { ($0["session"] as? [String: Any])?["session_date"] as? String }
                if days.contains(day) { found = candidate; break }
            }
            guard let found else { throw DevAPI.Failure.unexpected("reporting هالة absent", absence) }
            absence = found
        }
        guard let absenceId = absence.object["id"] as? String else { throw DevAPI.Failure.unexpected("the absence", absence) }
        if absence.object["status"] as? String == "reported" {
            absence = try await office.send("POST", "\(m)/absences/\(absenceId)/confirm", [:])
            guard absence.status == 200 else { throw DevAPI.Failure.unexpected("confirming the absence", absence) }
        }
        let sessions = absence.object["affected_sessions"] as? [[String: Any]] ?? []
        guard let affected = sessions.first(where: { ($0["session"] as? [String: Any])?["session_date"] as? String == day }),
              let session = affected["session"] as? [String: Any], let sessionId = session["id"] as? String
        else { return nil }
        let label = (session["group"] as? [String: Any])?["label"] as? String ?? ""
        let current = affected["decision"] as? [String: Any]
        if current?["kind"] as? String == "assigned",
           (current?["substitute"] as? [String: Any])?["staff_id"] as? String == AccessFixtures.staffKhaled,
           let id = current?["id"] as? String {
            return Cover(absenceId: absenceId, sessionId: sessionId, groupLabel: label, decisionId: id)
        }
        // خالد is free at 08:00 from Sunday to Tuesday; on other days he is chosen through the override.
        let options = try await office.get("\(m)/sessions/\(sessionId)/cover-options")
        let overridden = (options.object["override"] as? [[String: Any]] ?? [])
            .contains { $0["staff_id"] as? String == AccessFixtures.staffKhaled }
        var body: [String: Any] = [
            "absence_id": absenceId, "kind": "assigned", "substitute_staff_id": AccessFixtures.staffKhaled,
            "change_reason": "اختبار الوصول (017 T060)",
        ]
        if let id = current?["id"] as? String { body["expected_decision_id"] = id }
        if overridden { body["override_reason"] = "اختبار الوصول (017 T060)" }
        let decided = try await office.send("PUT", "\(m)/sessions/\(sessionId)/cover", body)
        guard decided.status == 200 || decided.status == 201, let id = decided.object["id"] as? String else {
            throw DevAPI.Failure.unexpected("assigning خالد", decided)
        }
        return Cover(absenceId: absenceId, sessionId: sessionId, groupLabel: label, decisionId: id)
    }

    /// The office removes the substitute: the session becomes "uncovered, decided" with a note, which ends the
    /// assignment. خالد submitted nothing, so his access ends at once (0028 `app.student_ids_in_reach`).
    static func endCover(_ cover: Cover, office: DevPerson) async throws {
        let m = "m/\(AccessFixtures.sidrDirectorMembership)"
        let decided = try await office.send("PUT", "\(m)/sessions/\(cover.sessionId)/cover", [
            "absence_id": cover.absenceId, "kind": "uncovered", "note": "اختبار الوصول (017 T060)",
            "expected_decision_id": cover.decisionId, "change_reason": "اختبار الوصول (017 T060)",
        ])
        guard decided.status == 200 || decided.status == 201 else { throw DevAPI.Failure.unexpected("removing خالد", decided) }
    }

    // MARK: Memberships (001 US3)

    /// An office person ends `target` today (001 `POST …/admin/memberships/{id}/end`).
    static func endMembership(_ target: String, office: DevPerson, officeMembership: String) async throws {
        let ended = try await office.send(
            "POST", "m/\(officeMembership)/admin/memberships/\(target)/end", ["reason": "اختبار الوصول (017 T060)"]
        )
        guard ended.status == 200 else { throw DevAPI.Failure.unexpected("ending membership \(target)", ended) }
    }

    // MARK: Inbox (005)

    /// The office publishes a notice to one staff membership and returns the alert link's locator for that
    /// recipient (005 `delivery::locator`: the membership id, then the recipient id, base64url).
    static func publishStaffNotice(
        _ body: String, to recipientMembership: String, office: DevPerson, officeMembership: String
    ) async throws -> String {
        let m = "m/\(officeMembership)/inbox"
        let draft = try await office.send("POST", "\(m)/drafts", [
            "body": body,
            "selection": ["mode": "selected_staff", "staffMembershipIds": [recipientMembership]],
            "flags": ["important": false, "requestAcknowledgement": false, "pinUntil": NSNull()],
        ], idempotent: true)
        guard let draftId = draft.object["id"] as? String else { throw DevAPI.Failure.unexpected("the draft", draft) }
        let preview = try await office.send("POST", "\(m)/drafts/\(draftId)/preview", [:])
        guard let digest = preview.object["audienceDigest"] as? String, preview.object["recipientCount"] as? Int == 1 else {
            throw DevAPI.Failure.unexpected("the preview", preview)
        }
        let published = try await office.send(
            "POST", "\(m)/drafts/\(draftId)/publish",
            ["draftRevision": draft.object["revision"] as? Int ?? 1, "audienceDigest": digest], idempotent: true
        )
        guard let noticeId = published.object["id"] as? String else { throw DevAPI.Failure.unexpected("publishing", published) }
        let recipients = try await office.get("\(m)/notices/\(noticeId)/recipients")
        guard let recipient = (recipients.object["items"] as? [[String: Any]])?.first?["id"] as? String else {
            throw DevAPI.Failure.unexpected("the recipients", recipients)
        }
        return try locator(membership: recipientMembership, recipient: recipient)
    }

    static func locator(membership: String, recipient: String) throws -> String {
        guard let a = UUID(uuidString: membership), let b = UUID(uuidString: recipient) else {
            throw DevAPI.Failure.unexpected("a locator of \(membership) and \(recipient)", DevAnswer(status: 0, data: Data()))
        }
        var bytes = withUnsafeBytes(of: a.uuid) { Data($0) }
        bytes.append(withUnsafeBytes(of: b.uuid) { Data($0) })
        return bytes.base64EncodedString()
            .replacingOccurrences(of: "+", with: "-").replacingOccurrences(of: "/", with: "_").replacingOccurrences(of: "=", with: "")
    }

    /// The alert link as the devserver writes it (`/inbox/open/{locator}` on its own origin, which debug builds
    /// accept as an inbox link, `NotificationHub.apiOrigin`).
    static func inboxLink(_ locator: String) -> URL? {
        TestServer.origin.flatMap { URL(string: $0.absoluteString.trimmingCharacters(in: CharacterSet(charactersIn: "/")) + "/inbox/open/\(locator)") }
    }
}

/// The messages of `locales/{ar,fr,en}.ftl`, read from the repository on this Mac. A label matches a Fluent id
/// in any of the three languages: a person's or a school's preference decides the language once signed in.
struct AccessLabels {
    private var messages: [String: [String]] = [:]

    init() {
        // This file's own path, so the repository is found wherever the labels are made.
        let root = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        for language in ["ar", "fr", "en"] {
            let url = root.appendingPathComponent("locales/\(language).ftl")
            guard let text = try? String(contentsOf: url, encoding: .utf8) else { continue }
            for line in text.split(separator: "\n") {
                guard let range = line.range(of: " = "), !line.hasPrefix(" "), !line.hasPrefix("#") else { continue }
                messages[String(line[..<range.lowerBound]), default: []].append(String(line[range.upperBound...]))
            }
        }
    }

    /// The three translations of `id` (the id itself when the file was not found).
    func all(_ id: String) -> [String] { messages[id] ?? [id] }

    /// Matches an element whose label is `id` in any language.
    func label(_ id: String) -> NSPredicate { NSPredicate(format: "label IN %@", all(id)) }

    /// Matches an element whose label starts with `id` in any language (labels that carry a count).
    func prefix(_ id: String) -> NSPredicate {
        NSCompoundPredicate(orPredicateWithSubpredicates: all(id).map { NSPredicate(format: "label BEGINSWITH %@", $0) })
    }
}
