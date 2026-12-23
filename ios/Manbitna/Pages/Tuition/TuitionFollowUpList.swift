import SwiftUI

/// The fee follow-up as a data view (046 T019; P42): overdue, due this month, paid, all, with one line of
/// totals for the results shown.
struct TuitionFollowUpList: View {
    struct Item: Decodable, Sendable {
        let id: String
        let studentName: String
        let payerId: String?
        let payerName: String?
        let nextDueOn: String?
        let outstanding: Int64
        let status: String
    }

    let source: any QueueSource
    let format: TuitionContext
    /// Whether the role records payments.
    let canRecord: Bool
    let open: (SchoolRoute) -> Void

    @Environment(\.l10n) private var l10n

    var body: some View {
        let words = TuitionFormat(context: format, l10n: l10n)
        QueueView<Item>(
            source: source, path: "/tuition/charges",
            views: [
                ("overdue", l10n.t("tuition-status-overdue")), ("month", l10n.t("tuition-view-month")),
                ("paid", l10n.t("tuition-status-paid")), ("all", l10n.t("behaviour-filter-all")),
            ],
            filters: [("month", l10n.t("tuition-filter-month")), ("group", l10n.t("tuition-filter-group"))],
            searchLabel: l10n.t("tuition-filter-search"), emptyText: l10n.t("tuition-followup-empty"),
            printName: l10n.t("tuition-followup-title"),
            onOpen: { open(SchoolRoute(.TuitionCharge, id: $0.id)) },
            header: { page in
                guard let totals = page?.totals, !totals.isEmpty else { return nil }
                return AnyView(
                    AbsenceLine(text: totals.map { "\($0.label) \(mbLtr($0.text))" }.joined(separator: " · "), strong: true)
                        .padding(.vertical, Tokens.Space.s2)
                        .padding(.horizontal, -Tokens.Space.s3)
                )
            },
            row: { item, _ in
                let payer = item.payerId
                return (item.id, MbDataRow(
                    id: item.id, title: item.studentName,
                    second: [item.payerName, words.day(item.nextDueOn), words.amount(item.outstanding)]
                        .compactMap { $0 }.joined(separator: " · "),
                    chip: MbDataChip(kind: TuitionFormat.statusKind(item.status), label: words.status(item.status)),
                    button: payer.flatMap { payer in
                        canRecord && item.outstanding > 0
                            ? MbDataAction(label: l10n.t("tuition-pay-action"), icon: "banknote") {
                                open(SchoolRoute(.RecordPayment, id: payer))
                            } : nil
                    },
                    menu: payer.map { payer in
                        [MbDataAction(label: l10n.t("tuition-open-account"), icon: "wallet") {
                            open(SchoolRoute(.TuitionPayer, id: payer))
                        }]
                    } ?? []
                ))
            }
        )
    }
}
