import SwiftUI

/// Late registers (046 T014): the views of the web, a reminder per row and for a selection.
struct LateRegistersView: View {
    struct Item: Decodable, Sendable {
        struct Named: Decodable, Sendable { let id: String?; let name: String? }
        struct Group: Decodable, Sendable { let id: String; let label: String }
        struct Session: Decodable, Sendable {
            let id: String
            let group: Group
            let session_date: String
            let start_time: String
            let end_time: String
        }
        let session: Session
        let teacher: Named?
        let last_reminded_at: String?
    }

    let source: any QueueSource
    /// The school's date: a row of another day says which.
    let today: String
    let open: (SchoolRoute) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @WrittenDates private var dates

    var body: some View {
        QueueView<Item>(
            source: source, path: "/registers/outstanding",
            views: [
                ("today", l10n.t("outstanding-range-today")),
                ("week", l10n.t("outstanding-range-week", digits.format("7"))),
                ("unreminded", l10n.t("outstanding-view-unreminded")),
            ],
            filters: [
                ("teacher", l10n.t("ui-col-teacher")), ("date", l10n.t("ui-col-date")),
                ("progress", l10n.t("outstanding-col-progress")),
            ],
            searchLabel: l10n.t("outstanding-search"), emptyText: l10n.t("outstanding-empty"),
            printName: l10n.t("outstanding-title"),
            bulk: [("remind", MbDataAction(label: l10n.t("outstanding-remind"), icon: "bell"))],
            onOpen: { open(route($0)) },
            row: { item, run in
                let id = item.session.id
                let sent = item.last_reminded_at != nil
                let teacher = item.teacher?.name ?? l10n.t("schedule-no-teacher")
                let day = item.session.session_date == today ? nil : dates.day(item.session.session_date)
                let time = timeRange(item.session.start_time, item.session.end_time, digits)
                return (id, MbDataRow(
                    id: id, title: item.session.group.label,
                    // The teacher first: the line is cut at its end, and the reminder goes to them.
                    second: [teacher, time, day].compactMap { $0 }.joined(separator: " · "),
                    chip: sent ? MbDataChip(kind: .neutral, label: l10n.t("outstanding-reminded")) : nil,
                    button: sent ? nil : MbDataAction(label: l10n.t("outstanding-remind"), icon: "bell") {
                        run { try await source.post("/sessions/\(id)/register/remind", json: Data("{}".utf8)) }
                    },
                    menu: [MbDataAction(label: l10n.t("outstanding-open"), icon: "clipboard-check") { open(route(item)) }]
                ))
            }
        )
    }

    private func route(_ item: Item) -> SchoolRoute {
        SchoolRoute(.Register, id: item.session.id, relatedId: item.session.group.id, date: item.session.session_date)
    }
}
