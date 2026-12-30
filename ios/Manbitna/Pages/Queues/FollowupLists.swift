import SwiftUI

/// The announced pupils come in their own field, because they may have no mark (059 plan): here they are rows as the others.
struct AbsentPupilsSource: QueueSource {
    let school: any QueueSource

    func page(_ path: String, query: [(String, String)]) async throws(APIError) -> Data {
        let data = try await school.page(path, query: query)
        guard var page = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any], let announced = page["announced"] else { return data }
        page["items"] = announced
        return (try? JSONSerialization.data(withJSONObject: page)) ?? data
    }

    func post(_ path: String, json: Data?) async throws(APIError) -> Data { try await school.post(path, json: json) }
}

/// Absent pupils (046 T016): to call, called, all; the row's button is the call. «مُبلَّغ عنهم» lists the pupils whose
/// family announced the day, marked or not, and never says why (059 FR-009, FR-013).
struct AbsentPupilsList: View {
    struct Item: Decodable, Sendable {
        struct Student: Decodable, Sendable { let id: String; let name: String }
        struct Group: Decodable, Sendable { let id: String; let label: String }
        struct Contact: Decodable, Sendable { let attempts: Int; let last_outcome: String? }
        let student: Student
        let group: Group
        let mark: String?
        let mark_id: String?
        let contact: Contact
        /// On a mark of the other views: the family told.
        let announced: Bool?
        /// The report and its days, on a row of the announced view only.
        let id: String?
        let first_day: String?
        let last_day: String?
    }

    let source: any QueueSource
    /// Whether the role may call guardians (`contact_visibility`).
    let canCall: Bool
    var startView: String?
    let open: (SchoolRoute) -> Void

    @Environment(\.l10n) private var l10n
    @WrittenDates private var dates

    var body: some View {
        QueueView<Item>(
            source: source, path: "/attendance/absent-pupils",
            views: [
                ("tocall", l10n.t("contact-view-to-call")),
                ("called", l10n.t("contact-called")),
                ("all", l10n.t("behaviour-filter-all")),
                ("announced", l10n.t("contact-view-announced")),
            ],
            filters: [("date", l10n.t("ui-col-date")), ("group", l10n.t("ui-col-group"))],
            searchLabel: l10n.t("contact-absent-search"), emptyText: l10n.t("contact-absent-empty"),
            printName: l10n.t("contact-absent-title"),
            onOpen: { open($0.first_day == nil ? history($0) : reports($0)) },
            startView: startView,
            row: { item, _ in
                let id = item.id ?? item.mark_id ?? item.student.id
                return (id, Self.row(item, id: id, l10n: l10n, dates: dates, canCall: canCall, open: open))
            }
        )
    }

    static func row(_ item: Item, id: String, l10n: L10n, dates: SchoolDates, canCall: Bool, open: @escaping (SchoolRoute) -> Void) -> MbDataRow {
        let days = item.first_day.map { dates.absence($0, item.last_day ?? $0, l10n) }
        let calls = item.contact.attempts
        let followup = item.contact.last_outcome.map { "\(l10n.t("contact-called")): \(OfficeWords.outcome($0, l10n))" }
            ?? l10n.t(calls > 0 ? "contact-called" : item.announced == true ? "contact-announced" : "contact-not-called")
        let call = MbDataAction(label: l10n.t("contact-call-action"), icon: "phone") {
            open(SchoolRoute(.CallGuardian, id: item.student.id, relatedId: item.mark_id))
        }
        let told = if days != nil {
            MbDataAction(label: l10n.t("absence-notice-cancel"), icon: "x", danger: true) { open(reports(item, start: item.id)) }
        } else if item.announced == true {
            MbDataAction(label: l10n.t("absence-notice-title"), icon: "calendar") { open(reports(item)) }
        } else {
            MbDataAction(label: l10n.t("absence-notice-office-record"), icon: "calendar") { open(reports(item, start: AbsenceNoticesModel.startNew)) }
        }
        return MbDataRow(
            id: id, title: item.student.name,
            second: [item.group.label, days, days == nil || calls > 0 ? followup : nil].compactMap { $0 }.joined(separator: " · "),
            chip: item.mark.map { MbDataChip(kind: OfficeWords.markKind($0), label: OfficeWords.mark($0, l10n)) }
                ?? MbDataChip(kind: .neutral, label: l10n.t("contact-not-marked")),
            button: canCall ? call : nil,
            menu: [MbDataAction(label: l10n.t("pupil-attendance-title"), icon: "clipboard-check") { open(history(item)) }, told]
        )
    }

    private static func history(_ item: Item) -> SchoolRoute { SchoolRoute(.PupilAttendance, id: item.student.id) }

    /// The pupil's reports; `start` opens a new one or cancels the one with that id.
    private static func reports(_ item: Item, start: String? = nil) -> SchoolRoute {
        SchoolRoute(.PupilAbsences, id: item.student.id, prefill: start.map { ["start": $0] } ?? [:])
    }

    private func history(_ item: Item) -> SchoolRoute { Self.history(item) }
    private func reports(_ item: Item) -> SchoolRoute { Self.reports(item) }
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
    @WrittenDates private var dates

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
                let day = dates.day(item.session.session_date)
                let time = timeRange(item.session.start_time, item.session.end_time, digits)
                let counts = [("mark-present", item.counts.present), ("mark-absent", item.counts.absent)]
                    .map { "\(l10n.t($0.0)) \(digits.format(String($0.1)))" }
                    .joined(separator: " · ")
                return (id, MbDataRow(
                    id: id, title: item.session.group.label,
                    second: "\(day) · \(time) · \(counts)",
                    button: MbDataAction(label: l10n.t("release-action"), icon: "send") {
                        run { try await source.post("/sessions/\(id)/register/release", json: Data("{}".utf8)) }
                    },
                    menu: [MbDataAction(label: l10n.t("outstanding-open"), icon: "clipboard-check") { openRegister(id) }]
                ))
            }
        )
    }
}
