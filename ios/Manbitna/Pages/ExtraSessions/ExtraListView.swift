import SwiftUI

/// «الحصص الإضافية» for the direction (039 US2; mockups 2.2): period and filter chips in the school tint, the week
/// summary, uniform rows, «اطّلعت على الكل», and one session as a bottom sheet with its facts, reason, check,
/// history and actions.
struct ExtraListView: View {
    @State private var model: ExtraListModel
    let monthNames: String?
    let open: (SchoolRoute) -> Void

    @State private var cancelling: Extra.Session?
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(model: ExtraListModel, monthNames: String?, open: @escaping (SchoolRoute) -> Void) {
        _model = State(initialValue: model)
        self.monthNames = monthNames
        self.open = open
    }

    var body: some View {
        PageFormatReader(monthNames: monthNames) { format in
            SchedPage {
                HStack(spacing: Tokens.Space.s2) {
                    MbButton(l10n.t("extra-add-action"), variant: .secondary, icon: "plus") { open(SchoolRoute(.ExtraSessionForm)) }
                    MbIconButton(icon: "settings", label: l10n.t("extra-types-title")) { open(SchoolRoute(.ExtraSessionTypes)) }
                }
                FailureBanner(failure: model.failure, onRetry: { Task { await model.load() } }) { model.clearFailure() }
                NoticeBanner(text: model.notice.map { l10n.t($0) }, onClose: model.clearNotice)
                chips
                if let page = model.page {
                    summary(page.summary)
                    if model.hasUnseen {
                        MbButton(l10n.t("extra-seen-all"), variant: .quiet, icon: "check") { Task { await model.markAllSeen() } }
                            .accessibilityIdentifier("extra.seen-all")
                    }
                    if page.items.isEmpty {
                        MbEmptyState(text: l10n.t("extra-empty"), icon: "calendar-days").frame(maxWidth: .infinity)
                    } else {
                        MbListCard {
                            ForEach(page.items) { session in row(session, last: session.id == page.items.last?.id, format) }
                        }
                    }
                } else if model.failure == nil {
                    MbSkeleton(rows: 4)
                }
            }
            .mbLoad(id: model.loadKey, owner: model) { await model.load(); return model.failure == nil }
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
            .mbBottomSheet(isPresented: Binding(get: { cancelling != nil }, set: { if !$0 { cancelling = nil } }), title: l10n.t("extra-cancel-title")) {
                if let session = cancelling {
                    ExtraCancelForm { reason in
                        let done = await model.cancel(session.id, reason: reason)
                        if done { cancelling = nil }
                        return done
                    } onKeep: { cancelling = nil }
                }
            }
        }
    }

    // MARK: Filters and summary

    private var chips: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbChipFlowLayout(spacing: 6, lineSpacing: 6) {
                ForEach(Extra.Period.allCases, id: \.self) { period in
                    ExtraChoiceChip(label: l10n.t("extra-period-\(period.rawValue)"), selected: model.period == period) { model.period = period }
                }
            }
            MbChipFlowLayout(spacing: 6, lineSpacing: 6) {
                ExtraChoiceChip(label: l10n.t("extra-filter-all"), selected: model.filter == nil) { model.filter = nil }
                ForEach(Extra.Filter.allCases, id: \.self) { filter in
                    ExtraChoiceChip(label: l10n.t("extra-filter-\(filter.rawValue)"), selected: model.filter == filter) { model.filter = filter }
                }
            }
        }
    }

    private func summary(_ summary: Extra.Summary) -> some View {
        let parts = [
            digits.format(l10n.t("extra-summary-count", summary.count)),
            digits.format(l10n.t("extra-summary-teachers", digits.format(summary.byTeachers))),
            l10n.t("extra-summary-time", isolate(digits.format(ExtraListText.duration(minutes: summary.minutes)))),
        ]
        return Text(verbatim: parts.joined(separator: " · ")).mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
            .accessibilityIdentifier("extra.summary")
    }

    /// One uniform row: group, then when, teacher and type; the state word at the end.
    private func row(_ session: Extra.Session, last: Bool, _ format: PageFormat) -> some View {
        MbListRow(
            primary: session.group.name,
            secondary: [format.date(session.date), format.time(session.from, session.to), session.teacher.name, session.type.label]
                .joined(separator: " · "),
            showDivider: !last, onTap: { Task { await model.open(session.id) } },
            trailing: {
                HStack(spacing: Tokens.Space.s2) {
                    MbStatusChip(kind: ExtraState.kind(session), label: l10n.t(ExtraState.key(session)), showsIcon: false)
                    MbChevron()
                }
            }
        )
        .environment(\.mbRowWraps, true)
        .accessibilityIdentifier("extra.row")
    }

    // MARK: Sheet

    @ViewBuilder private func sheet(_ format: PageFormat) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if let detail = model.detail {
                ExtraDetailContent(detail: detail, format: format)
                let s = detail.session
                VStack(spacing: Tokens.Space.s2) {
                    if s.seen == false {
                        MbButton(l10n.t("extra-seen"), icon: "check", size: .wide) { Task { await model.markSeen(s.id) } }
                    }
                    if s.editable && !s.cancelled {
                        MbButton(l10n.t("extra-edit"), variant: .secondary, icon: "pencil", size: .wide) {
                            model.close()
                            open(SchoolRoute(.ExtraSessionForm, id: s.id))
                        }
                        MbButton(l10n.t("extra-cancel-session"), variant: .danger, size: .wide) {
                            cancelling = s
                        }
                    }
                    MbButton(l10n.t("extra-open-session"), variant: .quiet, size: .wide) {
                        model.close()
                        open(s.route)
                    }
                }
            } else {
                MbSkeleton(rows: 5)
            }
        }
        .padding(Tokens.Space.s4)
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
            MbDetailRow(label: l10n.t("extra-col-when"), value: "\(format.date(s.date)) · \(format.time(s.from, s.to))"),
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
            event.at.map { format.digits.format(ExtraListText.stamp($0)) },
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

extension ExtraListText {
    /// `2026-12-15 14:05` in the phone's zone: the history's moment, digits as the school writes them.
    static func stamp(_ date: Date) -> String {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyy-MM-dd HH:mm"
        return f.string(from: date)
    }
}

/// The cancel dialog of an extra session (FR-026): an optional reason, then «إلغاء الحصة» or «تراجع».
struct ExtraCancelForm: View {
    let onCancel: (String) async -> Bool
    let onKeep: () -> Void

    @State private var reason = ""
    @State private var sending = false
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            SchedBody(text: l10n.t("extra-cancel-lead"))
            MbTextArea(
                label: l10n.t("extra-field-reason"), text: $reason, maxChars: ExtraFormModel.reasonLimit,
                help: l10n.t("extra-field-reason-hint"),
                error: reason.schedTrimmed.count > ExtraFormModel.reasonLimit ? l10n.t("extra-error-reason-length") : nil
            )
            MbButton(
                l10n.t("extra-cancel-session"), variant: .dangerFill, size: .wide, loading: sending,
                enabled: reason.schedTrimmed.count <= ExtraFormModel.reasonLimit
            ) {
                Task {
                    sending = true
                    _ = await onCancel(reason)
                    sending = false
                }
            }
            .accessibilityIdentifier("extra.cancel.confirm")
            MbButton(l10n.t("extra-cancel-keep"), variant: .secondary, size: .wide, action: onKeep)
        }
        .padding(Tokens.Space.s4)
    }
}
