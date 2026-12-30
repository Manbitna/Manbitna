import SwiftUI

/// «الحصص الإضافية» for the direction (039 US2) as the one data view (046 T030): the web's views and filters, one
/// session as a bottom sheet with its facts, reason, check, history and actions.
struct ExtraListView: View {
    struct Item: Decodable, Sendable {
        let session_id: String
        let title: String
        let second: String
        let state_kind: String?
        let state_label: String?
        let seen: Bool?
    }

    @State private var model: ExtraListModel
    let source: any QueueSource
    let monthNames: String?
    let open: (SchoolRoute) -> Void
    var startView: String?

    @Environment(\.l10n) private var l10n

    init(model: ExtraListModel, source: any QueueSource, monthNames: String?, startView: String? = nil, open: @escaping (SchoolRoute) -> Void) {
        _model = State(initialValue: model)
        self.source = source
        self.monthNames = monthNames
        self.open = open
        self.startView = startView
    }

    var body: some View {
        PageFormatReader(monthNames: monthNames) { format in
            VStack(spacing: Tokens.Space.s2) {
                FailureBanner(failure: model.failure, onRetry: { model.clearFailure() }) { model.clearFailure() }
                NoticeBanner(text: model.notice.map { l10n.t($0) }, onClose: model.clearNotice)
                list
            }
            .toolbar {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    MbIconButton(icon: "plus", label: l10n.t("extra-add-action")) { open(SchoolRoute(.ExtraSessionForm)) }
                    MbIconButton(icon: "settings", label: l10n.t("extra-types-title")) { open(SchoolRoute(.ExtraSessionTypes)) }
                    MbIconButton(icon: "circle-check", label: l10n.t("extra-seen-all")) { Task { await model.markAllSeen() } }
                        .accessibilityIdentifier("extra.seen-all")
                }
            }
            // The session the route names opens once, not on every return.
            .mbLoad(owner: model, name: "open", refreshable: false) { () async -> Void in
                if let id = model.openId { await model.open(id) }
            }
            .mbBottomSheet(
                isPresented: Binding(get: { model.openId != nil }, set: { if !$0 { model.close() } }),
                title: l10n.t("extra-form-details")
            ) {
                sheet(format)
            }
        }
    }

    private var list: some View {
        QueueView<Item>(
            source: source, path: "/extra-sessions",
            views: [
                ("upcoming", l10n.t("extra-view-upcoming")),
                ("unseen", l10n.t("extra-filter-unseen")),
                ("past", l10n.t("extra-view-past")),
            ],
            filters: [("date", l10n.t("ui-col-date")), ("group", l10n.t("extra-col-group")), ("filter", l10n.t("extra-filter-by"))],
            emptyText: l10n.t("extra-empty"), printName: l10n.t("extra-list-title"),
            onOpen: { item in Task { await model.open(item.session_id) } },
            startView: startView,
            refresh: model.changes,
            row: { item, _ in
                let id = item.session_id
                return (id, MbDataRow(
                    id: id, title: item.title, second: item.second,
                    chip: item.state_label.map { MbDataChip(kind: MbStatusKind(wire: item.state_kind), label: $0) },
                    button: item.seen == false ? MbDataAction(label: l10n.t("extra-seen"), icon: "circle-check") {
                        Task { await model.markSeen(id) }
                    } : nil,
                    menu: [MbDataAction(label: l10n.t("extra-open-session"), icon: "calendar-days") { Task { await model.open(id) } }]
                ))
            }
        )
    }

    // MARK: Sheet

    @ViewBuilder private func sheet(_ format: PageFormat) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if let detail = model.detail {
                ExtraDetailContent(detail: detail, format: format)
                let s = detail.session
                let openSession = {
                    model.close()
                    open(s.route)
                }
                let editable = s.editable && !s.cancelled
                let unseen: [MbDataAction] = s.seen == false
                    ? [MbDataAction(label: l10n.t("extra-open-session"), icon: "calendar-days", action: openSession)] : []
                let cancel: [MbDataAction] = editable
                    ? [MbDataAction(label: l10n.t("extra-cancel-session"), icon: "x", danger: true) {
                        model.close()
                        open(SchoolRoute(.SessionCancellation, id: s.id))
                    }] : []
                MbButtonRow(more: unseen + cancel) {
                    if editable {
                        MbButton(l10n.t("extra-edit"), variant: .secondary, icon: "pencil", size: .wide) {
                            model.close()
                            open(SchoolRoute(.ExtraSessionForm, id: s.id))
                        }
                    }
                    if s.seen == false {
                        MbButton(l10n.t("extra-seen"), icon: "check", size: .wide) { Task { await model.markSeen(s.id) } }
                    } else {
                        MbButton(l10n.t("extra-open-session"), size: .wide, action: openSession)
                    }
                }
            } else {
                MbSkeleton(rows: 5)
            }
        }
        .padding(Tokens.Space.s4)
    }
}

extension MbStatusKind {
    /// The chip kind a data view row names (`neutral`, `late`, …).
    init(wire: String?) {
        self = Self.allCases.first { "\($0)" == wire } ?? .neutral
    }
}

enum ExtraListText {
    /// `270` reads `4:30`.
    static func duration(minutes: Int) -> String {
        String(format: "%d:%02d", max(minutes, 0) / 60, max(minutes, 0) % 60)
    }
}

/// The facts of one extra session (FR-020, FR-035): when, where, who, type, reason or «لم يذكر المعلّم سببًا»,
/// note, the check with names (the direction's), and the history. Shared by the sheet and the dated page.
struct ExtraDetailContent: View {
    let detail: Extra.Detail
    let format: PageFormat

    @WrittenDates private var dates
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        let s = detail.session
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            HStack {
                Text(verbatim: s.group.name).mbText(theme.type.title).foregroundStyle(theme.colors.fg)
                    .frame(maxWidth: .infinity, alignment: .leading).accessibilityAddTraits(.isHeader)
                if s.cancelled {
                    MbStatusChip(kind: .neutral, label: l10n.t("extra-state-cancelled"), showsIcon: false)
                } else {
                    ExtraMarkChip()
                }
            }
            if s.needsDecision == true { MbBanner(kind: .warning, text: l10n.t("extra-needs-decision-hint")) }
            MbDetails(rows: rows(s))
            if let check = detail.check, !s.cancelled {
                ExtraCheckBlock(check: check)
            }
            if !detail.history.isEmpty {
                MbSectionHeader(text: l10n.t("extra-detail-history"))
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    ForEach(Array(detail.history.enumerated()), id: \.offset) { _, event in historyLine(event) }
                }
            }
        }
    }

    private func rows(_ s: Extra.Session) -> [MbDetailRow] {
        var rows = [
            MbDetailRow(label: l10n.t("extra-col-when"), value: "\(format.day(s.date)) · \(format.time(s.from, s.to))"),
        ]
        if let room = s.room { rows.append(MbDetailRow(label: l10n.t("extra-field-room"), value: room.name)) }
        rows.append(MbDetailRow(label: l10n.t("extra-col-teacher"), value: s.teacher.name))
        rows.append(MbDetailRow(label: l10n.t("extra-detail-type"), value: s.type.label))
        let reason = detail.reason?.schedTrimmed ?? ""
        rows.append(MbDetailRow(label: l10n.t("extra-detail-reason"), value: reason.isEmpty ? l10n.t("extra-no-reason") : reason))
        if let note = s.note?.schedTrimmed, !note.isEmpty { rows.append(MbDetailRow(label: l10n.t("extra-detail-note"), value: note)) }
        if let by = s.addedByName { rows.append(MbDetailRow(label: l10n.t("extra-col-state"), value: l10n.t("extra-added-by", by))) }
        return rows
    }

    private func historyLine(_ event: Extra.Event) -> some View {
        let parts: [String?] = [
            ExtraHistoryWords.text(ExtraHistoryWords.event(event.kind), l10n), event.actor,
            event.channel.flatMap { ExtraHistoryWords.text(ExtraHistoryWords.channel($0), l10n) },
            event.at.map(dates.moment),
        ]
        return VStack(alignment: .leading, spacing: 2) {
            Text(verbatim: parts.compactMap { $0 }.joined(separator: " · ")).mbText(theme.type.small).foregroundStyle(theme.colors.fg)
            if let reason = event.reason?.schedTrimmed, !reason.isEmpty {
                Text(verbatim: reason).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            }
        }
        .accessibilityElement(children: .combine)
    }
}
