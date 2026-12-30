import Foundation

/// One class as people read it: its group, when and where (015 FR-039). Never the object the server sent.
struct HomeSession: Equatable, Identifiable, Sendable {
    /// The session's identifier (`SessionView.id`): what a register opens by.
    var id: String?
    var group: String
    var date: String?
    var start: String
    var end: String
    var room: String?
    var teacher: String?
    var cancelled: Bool

    var key: String { id ?? "\(group)|\(date ?? "")|\(start)" }
}

/// A person: a child, or a student on the enrolment queue.
struct HomePerson: Equatable, Identifiable, Sendable {
    /// `student_id` when the server sent it (a guardian's children).
    var id: String?
    var name: String
    var detail: String?
}

enum HomeItem: Equatable, Sendable {
    case session(HomeSession)
    case person(HomePerson)
}

/// The role home as the school sent it (001 `Home`), reduced to what the screen draws. Parsed from the
/// stored snapshot and from the network the same way, so what shows first is what shows after.
struct HomeContent: Equatable, Sendable {
    struct Section: Equatable, Identifiable, Sendable {
        /// `HomeSection.id`, for example `next_session`.
        var id: String
        var items: [HomeItem]
        /// Items the app could not understand: counted, never printed.
        var unreadable: Int
        /// How many items the server sent, readable or not.
        var sent: Int
    }

    var role: String
    var sections: [Section]
    /// 005 FR-017, guardians and students: false hides «مراسلة المدرسة». Nil from older servers.
    var canMessageSchool: Bool?

    func section(_ id: String) -> Section? { sections.first { $0.id == id } }

    /// The teacher's next session: a cancelled one is never it (012 FR-022).
    var nextSession: HomeSession? {
        section("next_session")?.items.lazy.compactMap { if case .session(let s) = $0, !s.cancelled { s } else { nil } }.first
    }

    /// The guardian's children, from the `children` section.
    var children: [HomePerson] {
        section("children")?.items.compactMap { if case .person(let p) = $0 { p } else { nil } } ?? []
    }

    /// Nil when the data is not a home: the cached copy is then ignored and the network asked.
    init?(json: Data) {
        guard let root = (try? JSONSerialization.jsonObject(with: json)) as? [String: Any],
              let role = root["role"] as? String, let sections = root["sections"] as? [[String: Any]]
        else { return nil }
        self.role = role
        canMessageSchool = root["can_message_school"] as? Bool
        self.sections = sections.compactMap { section in
            guard let id = section["id"] as? String else { return nil }
            let raw = (section["items"] as? [[String: Any]]) ?? []
            let read = Self.readItems(raw)
            return Section(id: id, items: read.items, unreadable: read.unreadable, sent: raw.count)
        }
    }

    init(role: String, sections: [Section]) {
        self.role = role
        self.sections = sections
    }

    /// Maps the server's home items to typed rows (Android `readHomeItems`). A session needs its group and
    /// both times; a person needs a name. Anything else is counted as unreadable so the screen can say so
    /// in words instead of printing the object.
    static func readItems(_ items: [[String: Any]]) -> (items: [HomeItem], unreadable: Int) {
        var read: [HomeItem] = []
        var unreadable = 0
        for item in items {
            let group = (item["group"] as? [String: Any]).flatMap { text($0, "label") }
            let start = text(item, "start_time")
            let end = text(item, "end_time")
            let name = text(item, "name") ?? text(item, "name_ar") ?? text(item, "name_latin")
            if let group, let start, let end {
                read.append(.session(HomeSession(
                    id: text(item, "id"), group: group, date: text(item, "session_date"), start: start, end: end,
                    room: (item["room"] as? [String: Any]).flatMap { text($0, "name") },
                    teacher: (item["teacher"] as? [String: Any]).flatMap { text($0, "name") },
                    cancelled: text(item, "status") == "cancelled"
                )))
            } else if let name {
                read.append(.person(HomePerson(
                    id: text(item, "student_id") ?? text(item, "id"), name: name, detail: text(item, "school_number")
                )))
            } else {
                unreadable += 1
            }
        }
        return (read, unreadable)
    }

    private static func text(_ object: [String: Any], _ key: String) -> String? {
        guard let value = object[key] as? String else { return nil }
        let trimmed = value.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? nil : trimmed
    }
}
