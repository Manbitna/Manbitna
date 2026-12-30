import SwiftUI

/// School page PupilAbsences (059): every report of a pupil, for a verified guardian or the office.
@MainActor
enum AbsenceNoticesPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard context.route.page == .PupilAbsences, let studentId = context.route.id else { return nil }
        return AnyView(AbsenceNoticesPage(context: context, studentId: studentId))
    }
}

extension AppModel {
    func absenceNotices(_ studentId: String) -> AbsenceNoticesModel {
        AbsenceNoticesModel(
            service: AbsenceNoticesService(client: api.absences, membershipId: context?.membershipId ?? ""), studentId: studentId, office: access?.office == true
        )
    }
}

/// «إبلاغ عن غياب» of one child, and its sheet: nothing until the school says this guardian may report (FR-012).
struct ReportAbsenceBlock: View {
    /// Named in the sheet when the guardian has several children.
    let childName: String?
    @MbKept private var model: AbsenceNoticesModel

    init(app: AppModel, studentId: String, childName: String?) {
        self.childName = childName
        _model = MbKept(wrappedValue: app.absenceNotices(studentId), "absence-notices.\(studentId)")
    }

    var body: some View {
        VStack(spacing: 0) { ReportAbsenceButton(model: model) }
            .frame(maxWidth: .infinity)
            .absenceSheet(model, childName: childName)
            .mbLoad(owner: model, refreshable: false) { await model.load(); return model.failure == nil }
    }
}

struct ReportAbsenceButton: View {
    let model: AbsenceNoticesModel
    @Environment(\.l10n) private var l10n

    var body: some View {
        if model.list?.canReport == true {
            MbButton(l10n.t(model.office ? "absence-notice-office-record" : "absence-notice-action"), variant: .tinted, icon: "calendar", size: .wide, action: model.report)
                .accessibilityIdentifier("absence.report")
        }
    }
}

/// The child's page: the reports not over yet, the button, and the way to all of them.
struct ChildAbsencesSection: View {
    let open: (SchoolRoute) -> Void
    private let studentId: String
    @State private var model: AbsenceNoticesModel
    @Environment(\.l10n) private var l10n

    init(app: AppModel, studentId: String, open: @escaping (SchoolRoute) -> Void) {
        self.open = open
        self.studentId = studentId
        _model = State(initialValue: app.absenceNotices(studentId))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if let list = model.list, list.canReport || !list.items.isEmpty {
                MbSectionHeader(
                    text: l10n.t("absence-notice-title"), actionLabel: list.items.isEmpty ? nil : l10n.t("absence-notice-history"),
                    onAction: { open(SchoolRoute(.PupilAbsences, id: studentId)) }
                )
                VStack(spacing: Tokens.Space.s3) {
                    ForEach(list.items.filter { $0.state == "active" }) { AbsenceCard(notice: $0, model: model) }
                    ReportAbsenceButton(model: model)
                }
                .padding(.horizontal, Tokens.Space.s4)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .absenceSheet(model)
        .mbLoad(owner: model, refreshable: false) { await model.load(); return model.failure == nil }
    }
}

/// Every report with its history. The reason is shown here and nowhere else (FR-013).
struct AbsenceNoticesPage: View {
    let context: PageContext
    @State private var model: AbsenceNoticesModel
    /// A link says which pupil by id only, so the page asks for the name.
    @State private var name: String?
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    init(context: PageContext, studentId: String) {
        self.context = context
        _model = State(initialValue: context.app.absenceNotices(studentId))
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let name { Text(verbatim: name).mbText(theme.type.heading).foregroundStyle(theme.colors.fg) }
                if let failure = model.failure {
                    MbBanner(kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"), onAction: { Task { await model.load() } })
                }
                if let items = model.list?.items {
                    if items.isEmpty {
                        MbEmptyState(text: l10n.t("absence-notice-empty"), icon: "calendar").frame(maxWidth: .infinity, minHeight: 280)
                    }
                    ForEach(items) { AbsenceCard(notice: $0, model: model, history: true) }
                } else if model.failure == nil {
                    MbSkeleton(rows: 4)
                }
            }
            .padding(Tokens.Space.s4)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            ReportAbsenceButton(model: model).padding(Tokens.Space.s4).background(theme.colors.bg)
        }
        .background(theme.colors.bg)
        .absenceSheet(model)
        .mbLoad(owner: model) {
            await model.load()
            model.begin(context.route.prefill["start"])
            return model.failure == nil
        }
        .mbLoad(owner: model, name: "name") {
            name = await loadName() ?? name
            return name != nil
        }
    }

    private func loadName() async -> String? {
        guard model.office else { return try? await context.familyReader.childProfile(studentId: model.studentId).displayName }
        return try? await StudentsService.live(context.app, membershipId: context.familyMembershipId).getStudent(model.studentId).displayName
    }
}

extension SchoolDates {
    /// The days of a report: one session day, or «من … إلى …».
    func absence(_ first: String, _ last: String, _ l10n: L10n) -> String {
        first == last ? day(first) : l10n.t("absence-notice-range", day(first), day(last))
    }
}

struct AbsenceCard: View {
    let notice: AbsenceNotice
    let model: AbsenceNoticesModel
    var history = false

    @State private var open = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @WrittenDates private var dates

    var body: some View {
        let colors = theme.colors
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            HStack(spacing: Tokens.Space.s2) {
                Text(verbatim: dates.absence(notice.firstDay, notice.lastDay, l10n)).mbText(theme.type.bodyStrong).foregroundStyle(colors.fg)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
                MbStatusChip(kind: .neutral, label: l10n.t("absence-notice-state-\(notice.state)"), showsIcon: false)
            }
            if let category = notice.category {
                Text(verbatim: l10n.t("absence-notice-category-\(category)")).mbText(theme.type.body).foregroundStyle(colors.fg)
            }
            if open {
                ForEach(Array(notice.history.enumerated()), id: \.offset) { _, version in
                    Text(verbatim: line(version)).mbText(theme.type.small).foregroundStyle(colors.fg2).fixedSize(horizontal: false, vertical: true)
                }
            }
            if notice.canChange || notice.canCancel {
                MbButtonRow {
                    if notice.canChange {
                        MbButton(l10n.t("absence-notice-change"), variant: .secondary, size: .wide) { model.change(notice) }
                            .accessibilityIdentifier("absence.change")
                    }
                    if notice.canCancel {
                        MbButton(l10n.t("absence-notice-cancel"), variant: .danger, size: .wide) { model.cancel(notice) }
                            .accessibilityIdentifier("absence.cancel")
                    }
                }
            }
            if history, !open {
                MbButton(l10n.t("absence-notice-history"), variant: .quiet, size: .wide) { open = true }
            }
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
        .mbCard()
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("absence.card")
    }

    /// «إبلاغ · أنت · الثلاثاء 29 ديسمبر 08:10»; the office also reads how and why.
    private func line(_ v: AbsenceVersion) -> String {
        [
            l10n.t("absence-notice-event-\(v.event)"),
            v.byName ?? l10n.t("absence-notice-by-\(v.by)"),
            WireTime.date(v.at).map(dates.moment),
            notice.history.count > 1 ? dates.absence(v.firstDay, v.lastDay, l10n) : nil,
            v.channel.map { l10n.t("absence-notice-channel-\($0)") },
            v.reason,
        ].compactMap { $0 }.joined(separator: " · ")
    }
}

extension View {
    /// The one sheet of a new report, a change and a cancellation of `model`.
    func absenceSheet(_ model: AbsenceNoticesModel, childName: String? = nil) -> some View {
        modifier(AbsenceSheet(model: model, childName: childName))
    }
}

private struct AbsenceSheet: ViewModifier {
    let model: AbsenceNoticesModel
    let childName: String?
    @Environment(\.l10n) private var l10n
    @Environment(\.inviter) private var inviter

    func body(content: Content) -> some View {
        content.mbBottomSheet(
            isPresented: Binding(get: { model.draft != nil }, set: { if !$0 { model.dismiss() } }), title: model.draft.map(title)
        ) {
            if let draft = model.draft { AbsenceForm(model: model, draft: draft, childName: childName) }
        } footer: {
            if let draft = model.draft { footer(draft) }
        }
    }

    private func title(_ draft: AbsenceDraft) -> String {
        switch draft.kind {
        case .cancel: l10n.t("absence-notice-cancel")
        case .change: l10n.t("absence-notice-change-title")
        case .report: l10n.t(model.office ? "absence-notice-office-record" : "absence-notice-action")
        }
    }

    private func footer(_ draft: AbsenceDraft) -> some View {
        let cancelling = draft.kind == .cancel
        let send = cancelling ? "absence-notice-cancel" : draft.kind == .change ? "absence-notice-save" : model.office ? "action-save" : "absence-notice-send"
        let other = draft.problem?.notice != nil
        return VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if let problem = draft.problem, !other { ReportProblemBanner(problem: problem) }
            MbButtonRow {
                MbButton(l10n.t(cancelling ? "action-back" : "action-cancel"), variant: .secondary, size: .wide, action: model.dismiss)
                if !other {
                    MbButton(l10n.t(send), variant: cancelling ? .dangerFill : .primary, size: .wide, loading: draft.saving) {
                        Task { if let said = await model.send() { inviter?.toast.show(l10n.t(said)) } }
                    }
                    .accessibilityIdentifier("absence.send")
                }
            }
        }
    }
}

private struct ReportProblemBanner: View {
    let problem: AbsenceProblem
    @Environment(\.l10n) private var l10n

    var body: some View {
        MbBanner(kind: problem.error == nil ? .warning : .error, text: problem.key.map { l10n.t($0) } ?? problem.error?.userMessage(l10n) ?? "")
    }
}

struct AbsenceForm: View {
    private static let reasonMax = 280

    let model: AbsenceNoticesModel
    @Bindable var draft: AbsenceDraft
    let childName: String?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @WrittenDates private var dates

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            // The report to change instead, or this one as it is now, takes the place of the form, with its two actions.
            if let problem = draft.problem, let notice = problem.notice {
                ReportProblemBanner(problem: problem)
                AbsenceCard(notice: notice, model: model)
            } else {
                fields
            }
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder private var fields: some View {
        if let childName { line(childName, strong: true) }
        if draft.kind == .cancel { cancelFields } else { reportFields }
        if model.office, draft.kind != .report {
            MbTextArea(
                label: l10n.t("absence-notice-office-reason"), text: $draft.reason, maxChars: Self.reasonMax,
                help: l10n.t("presence-app-note-hint"), error: draft.refused["reason"].map { l10n.t($0) }, required: true
            )
            .onChange(of: draft.reason) { _, text in if text.count > Self.reasonMax { draft.reason = String(text.prefix(Self.reasonMax)) } }
        }
        // Written for families.
        if !model.office, draft.kind != .cancel { line(l10n.t("absence-notice-hint")) }
    }

    @ViewBuilder private var cancelFields: some View {
        if let notice = draft.notice {
            line(dates.absence(notice.firstDay, notice.lastDay, l10n), strong: true)
            // Over already: the office withdraws the whole report.
            line(l10n.t(notice.hasStarted && notice.state != "over" ? "absence-notice-cancel-started" : "absence-notice-cancel-body"))
        }
    }

    @ViewBuilder private var reportFields: some View {
        if draft.kind == .report {
            MbSegmented(
                options: [
                    MbOption(id: "today", label: l10n.t("absence-notice-today")),
                    MbOption(id: "tomorrow", label: l10n.t("absence-notice-tomorrow")),
                    MbOption(id: "other", label: l10n.t("absence-notice-other-days")),
                ],
                selectedId: draft.day.rawValue
            ) { draft.day = .init(rawValue: $0) ?? .today }
        }
        if draft.day == .other {
            if !model.office, draft.notice?.hasStarted == true {
                line(l10n.t("absence-notice-first-fixed", dates.day(draft.first)))
            } else {
                MbDateField(label: l10n.t("absence-notice-from"), iso: $draft.first)
            }
            MbDateField(label: l10n.t("absence-notice-until"), iso: $draft.last)
        }
        refusal("days")
        // Above the choices: under them it is off screen on a small phone.
        refusal("category")
        MbRadioGroup(
            legend: l10n.t("absence-notice-reason"),
            options: AbsenceNotice.categories.map { MbOption(id: $0, label: l10n.t("absence-notice-category-\($0)")) }, selectedId: draft.category
        ) { draft.category = $0 }
        if model.office, draft.kind == .report {
            MbRadioGroup(
                legend: l10n.t("absence-notice-channel"),
                options: ["phone", "desk"].map { MbOption(id: $0, label: l10n.t("absence-notice-channel-\($0)")) }, selectedId: draft.channel
            ) { draft.channel = $0 }
        }
    }

    @ViewBuilder private func refusal(_ field: String) -> some View {
        if let key = draft.refused[field] { MbFieldMessage(text: l10n.t(key), isError: true) }
    }

    private func line(_ text: String, strong: Bool = false) -> some View {
        Text(verbatim: text).mbText(strong ? theme.type.bodyStrong : theme.type.small)
            .foregroundStyle(strong ? theme.colors.fg : theme.colors.fg2)
            .fixedSize(horizontal: false, vertical: true)
    }
}
