import SwiftUI

/// Absent pupils (046 T016): to call, called, all; the row's button is the call.
struct AbsentPupilsList: View {
    struct Item: Decodable, Sendable {
        struct Student: Decodable, Sendable { let id: String; let name: String }
        struct Group: Decodable, Sendable { let id: String; let label: String }
        struct Contact: Decodable, Sendable { let attempts: Int; let last_outcome: String? }
        let student: Student
        let group: Group
        let mark: String
        let mark_id: String
        let contact: Contact
    }

    let source: any QueueSource
    /// Whether the role may call guardians (`contact_visibility`).
    let canCall: Bool
    let open: (SchoolRoute) -> Void

    @Environment(\.l10n) private var l10n

    var body: some View {
        QueueView<Item>(
            source: source, path: "/attendance/absent-pupils",
            views: [
                ("tocall", l10n.t("contact-view-to-call")),
                ("called", l10n.t("contact-called")),
                ("all", l10n.t("behaviour-filter-all")),
            ],
            filters: [("date", l10n.t("ui-col-date")), ("group", l10n.t("ui-col-group"))],
            searchLabel: l10n.t("contact-absent-search"), emptyText: l10n.t("contact-absent-empty"),
            printName: l10n.t("contact-absent-title"),
            onOpen: { open(history($0)) },
            row: { item, _ in
                let followup = item.contact.last_outcome.map { OfficeWords.outcome($0, l10n) }
                    ?? l10n.t(item.contact.attempts == 0 ? "contact-not-called" : "contact-called")
                let call = MbDataAction(label: l10n.t("contact-call-action"), icon: "phone") {
                    open(SchoolRoute(.CallGuardian, id: item.student.id, relatedId: item.mark_id))
                }
                return (item.mark_id, MbDataRow(
                    id: item.mark_id, title: item.student.name,
                    second: "\(item.group.label) · \(followup)",
                    chip: MbDataChip(kind: OfficeWords.markKind(item.mark), label: OfficeWords.mark(item.mark, l10n)),
                    button: canCall ? call : nil,
                    menu: [MbDataAction(label: l10n.t("pupil-attendance-title"), icon: "clipboard-check") { open(history(item)) }]
                ))
            }
        )
    }

    private func history(_ item: Item) -> SchoolRoute { SchoolRoute(.PupilAttendance, id: item.student.id) }
}

/// Register release (046 T016).
struct ReleaseQueueList: View {
    struct Item: Decodable, Sendable {
        struct Group: Decodable, Sendable { let label: String }
        struct Session: Decodable, Sendable {
            let id: String
            let group: Group
            let session_date: String
            let start_time: String
            let end_time: String
        }
        struct Counts: Decodable, Sendable { let present: Int; let absent: Int }
        let session: Session
        let counts: Counts
    }

    let source: any QueueSource
    let openRegister: (String) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        QueueView<Item>(
            source: source, path: "/registers/awaiting-release/view",
            printPath: "/registers/awaiting-release/print",
            views: [],
            filters: [("group", l10n.t("ui-col-group")), ("date", l10n.t("ui-col-date"))],
            emptyText: l10n.t("release-queue-empty"), printName: l10n.t("release-queue-title"),
            onOpen: { openRegister($0.session.id) },
            row: { item, run in
                let id = item.session.id
                let day = digits.format(String(item.session.session_date.dropFirst(5)))
                let time = digits.format("\(item.session.start_time.prefix(5))–\(item.session.end_time.prefix(5))")
                let counts = [("mark-present", item.counts.present), ("mark-absent", item.counts.absent)]
                    .map { "\(l10n.t($0.0)) \(digits.format(String($0.1)))" }
                    .joined(separator: " · ")
                return (id, MbDataRow(
                    id: id, title: item.session.group.label,
                    second: "\(mbLtr(day)) · \(mbLtr(time)) · \(counts)",
                    button: MbDataAction(label: l10n.t("release-action"), icon: "send") {
                        run { try await source.post("/sessions/\(id)/register/release", json: Data("{}".utf8)) }
                    },
                    menu: [MbDataAction(label: l10n.t("outstanding-open"), icon: "clipboard-check") { openRegister(id) }]
                ))
            }
        )
    }
}
