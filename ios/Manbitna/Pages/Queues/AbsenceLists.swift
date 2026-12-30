import SwiftUI

// The office's absence lists as data views (046 T015): cover desk, teacher absences, and the sessions one
// absence hits.

/// One session an absence hits, as the desk and the absence's page receive it.
struct CoverQueueItem: Decodable, Sendable {
    struct Group: Decodable, Sendable { let id: String; let label: String }
    struct Session: Decodable, Sendable {
        let id: String
        let group: Group
        let session_date: String
        let start_time: String
        let end_time: String
    }
    struct Teacher: Decodable, Sendable { let name: String }
    struct Decision: Decodable, Sendable {
        struct Substitute: Decodable, Sendable { let name: String }
        let substitute: Substitute?
    }
    let session: Session
    let absence_id: String
    let absence_status: String
    let absent_teacher: Teacher
    let state: String
    let decision: Decision?

    private var confirmed: Bool { absence_status == "confirmed" }

    private var optionsRoute: SchoolRoute {
        SchoolRoute(.CoverOptions, id: session.id, relatedId: absence_id, date: session.session_date)
    }

    private var historyRoute: SchoolRoute { SchoolRoute(.CoverHistory, id: session.id) }

    /// The choices of the session; an absence nobody confirmed is confirmed there first (FR-042).
    var route: SchoolRoute { optionsRoute }

    /// The notice composer addressed to the guardians of a group (004 FR-010).
    static func familiesRoute(group: String) -> SchoolRoute {
        SchoolRoute(.Inbox, relatedId: "compose", prefill: ["groups": group, "recipients": "guardians"])
    }

    /// `notifies` offers to write to the families of a covered session.
    func row(second: String, l10n: L10n, notifies: Bool, open: @escaping (SchoolRoute) -> Void) -> (id: String, row: MbDataRow) {
        (session.id, MbDataRow(
            id: session.id, title: session.group.label, second: second,
            chip: MbDataChip(kind: AbsenceWords.coverKind(state), label: AbsenceWords.cover(state, l10n)),
            button: confirmed
                ? MbDataAction(label: l10n.t("cover-action-decide"), icon: "user-plus") { open(optionsRoute) } : nil,
            menu: [MbDataAction(label: l10n.t("cover-action-history"), icon: "clock") { open(historyRoute) }]
                + (notifies && state == "assigned"
                    ? [MbDataAction(label: l10n.t("cover-notify-families"), icon: "message-circle") { open(Self.familiesRoute(group: session.group.id)) }]
                    : [])
        ))
    }
}

/// The cover desk of one day (today unless the date filter says another).
struct CoverDeskList: View {
    let source: any QueueSource
    let date: String?
    let setting: AbsencePageSetting
    /// The direction and administrators: they enter an absence for a teacher and write to families.
    let office: Bool
    let open: (SchoolRoute) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        QueueView<CoverQueueItem>(
            source: source, path: "/cover/desk",
            views: [("todecide", l10n.t("cover-view-to-decide")), ("decided", l10n.t("cover-view-decided"))],
            filters: [("date", l10n.t("ui-col-date")), ("teacher", l10n.t("ui-col-teacher"))],
            searchLabel: l10n.t("cover-search"), emptyText: l10n.t("cover-desk-empty"),
            printName: l10n.t("cover-desk-title"),
            onOpen: { open($0.route) },
            start: date.map { ["date": $0] } ?? [:],
            header: { page in
                AnyView(VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    // Recording an absence is one action from here (FR-041).
                    MbButtonRow {
                        MbButton(l10n.t("absence-office-title"), variant: .secondary, size: .wide) { open(SchoolRoute(.OfficeAbsences)) }
                        if office {
                            MbButton(l10n.t("absence-record"), icon: "plus", size: .wide) { open(SchoolRoute(.PickAbsentTeacher)) }
                                .accessibilityIdentifier("absence.record")
                        }
                    }
                    if let day = page?.date.flatMap(LocalDate.init(iso:)) {
                        AbsenceLine(
                            text: formatFullDate(day, language: l10n.language.rawValue, monthNames: setting.monthNames, digits: digits),
                            muted: true
                        )
                    }
                }
                .padding(.vertical, Tokens.Space.s2))
            },
            row: { item, _ in
                let second = [
                    AbsenceFormat.clock(item.session.start_time, item.session.end_time, digits: digits),
                    item.absent_teacher.name, item.decision?.substitute?.name,
                ].compactMap { $0 }.joined(separator: " · ")
                return item.row(second: second, l10n: l10n, notifies: office, open: open)
            }
        )
    }
}

/// The sessions one absence hits, under the absence itself (`header`).
struct AffectedSessionsList: View {
    let source: any QueueSource
    let absence: AbsenceRecord
    let setting: AbsencePageSetting
    let office: Bool
    let open: (SchoolRoute) -> Void
    let header: AnyView
    let onRefresh: () async -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    private var allDecided: Bool { absence.allDecided }

    var body: some View {
        QueueView<CoverQueueItem>(
            source: source, path: "/absences/\(absence.id)/sessions",
            views: [("todecide", l10n.t("cover-view-to-decide")), ("decided", l10n.t("cover-view-decided"))],
            filters: [], emptyText: l10n.t(
                absence.affectedSessions.isEmpty ? "absence-affected-empty" : allDecided ? "absence-affected-none-open" : "absence-affected-none-decided"
            ), printName: l10n.t("absence-affected-title"),
            onOpen: { open($0.route) },
            // Everything is decided: whoever just decided sees the result (004 FR-041).
            startView: allDecided ? "decided" : nil,
            header: { _ in header },
            onRefresh: onRefresh,
            row: { item, _ in
                let day = LocalDate(iso: item.session.session_date).map {
                    formatDayDate($0, language: l10n.language.rawValue, monthNames: setting.monthNames, digits: digits)
                } ?? mbLtr(digits.format(item.session.session_date))
                let when = "\(day) \(AbsenceFormat.clock(item.session.start_time, item.session.end_time, digits: digits))"
                let second = [when, item.decision?.substitute?.name].compactMap { $0 }.joined(separator: " · ")
                return item.row(second: second, l10n: l10n, notifies: office, open: open)
            }
        )
    }
}

/// Teacher absences, for the office and the coordinator.
struct OfficeAbsenceList: View {
    struct Item: Decodable, Sendable {
        struct Staff: Decodable, Sendable { let name: String }
        let id: String
        let staff: Staff
        let starts_at: String
        let ends_at: String
        let status: String
    }

    let source: any QueueSource
    let setting: AbsencePageSetting
    /// Whether the role enters an absence for a teacher.
    let canEnter: Bool
    let open: (SchoolRoute) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        QueueView<Item>(
            source: source, path: "/absences",
            views: [
                ("reported", l10n.t("absence-status-reported")), ("confirmed", l10n.t("absence-status-confirmed")),
                ("past", l10n.t("absence-view-past")),
            ],
            filters: [
                ("teacher", l10n.t("absence-field-teacher")), ("from", l10n.t("absence-field-starts")),
                ("to", l10n.t("absence-field-ends")),
            ],
            searchLabel: l10n.t("absence-search"), emptyText: l10n.t("absence-empty"),
            printName: l10n.t("absence-office-title"),
            onOpen: { open(detail($0)) },
            header: { _ in
                guard canEnter else { return nil }
                return AnyView(MbButton(l10n.t("absence-record"), icon: "plus", size: .wide) {
                    open(SchoolRoute(.PickAbsentTeacher))
                }.padding(.vertical, Tokens.Space.s2))
            },
            row: { item, run in
                let start = try? LenientISO8601().decode(item.starts_at)
                let end = try? LenientISO8601().decode(item.ends_at)
                var range = ""
                if let start, let end {
                    range = AbsenceFormat.range(start, end, setting, l10n: l10n, digits: digits)
                }
                // An absence that ended is in «past», where there is nothing left to confirm.
                let toConfirm = item.status == "reported" && (end.map { $0 > Date() } ?? false)
                return (item.id, MbDataRow(
                    id: item.id, title: item.staff.name, second: range,
                    chip: MbDataChip(kind: AbsenceWords.statusKind(item.status), label: AbsenceWords.status(item.status, l10n)),
                    button: toConfirm ? MbDataAction(label: l10n.t("absence-action-confirm"), icon: "check") {
                        run { try await source.post("/absences/\(item.id)/confirm", json: Data("{}".utf8)) }
                    } : nil,
                    menu: [MbDataAction(label: l10n.t("absence-action-open"), icon: "eye") { open(detail(item)) }]
                ))
            }
        )
    }

    private func detail(_ item: Item) -> SchoolRoute { SchoolRoute(.OfficeAbsence, id: item.id) }
}
