import QuickLook
import SwiftUI

struct ClassPrint: DirectoryPrinting {
    let service: any GroupsService
    var groupId: String?
    let state: MbDataViewState

    func document() async throws(APIError) -> Data { try await service.printClasses(groupId: groupId, state: state) }
}

/// 046: «مجموعاتي», the classes taught today.
struct MyGroupsList: View {
    let model: GroupsModel
    let onOpen: (String) -> Void

    @State private var listState = MbDataViewState()
    @State private var printing = DirectoryPrintModel()
    @Environment(\.l10n) private var l10n

    private var shown: [Sched.Group] {
        model.groups.filter { ArabicSearch.matches($0.label, listState.q) }
    }

    var body: some View {
        MbDataView(
            state: $listState,
            rows: shown.map {
                MbDataRow(id: $0.id, title: $0.label, second: "\($0.programmeName) · \(l10n.t("groups-count-plain", $0.studentCount))")
            },
            total: shown.count, emptyText: l10n.t("groups-teacher-empty"),
            searchLabel: l10n.t("groups-search-or-teacher"),
            phase: model.answered || model.failure == nil ? (model.answered ? .ready : .loading) : .failed,
            onRetry: { Task { await model.loadGroups() } },
            onOpen: { onOpen($0.id) }, bulk: [],
            printTitle: l10n.t("groups-teacher-title"),
            onPrint: { printed in
                Task { await printing.run(model.printSource(groupId: nil, state: printed), title: l10n.t("groups-teacher-title")) }
            },
            header: {
                if let failure = printing.failure { AbsenceProblemBanner(error: failure) }
            }
        )
        .quickLookPreview($printing.document)
        .mbLoad(owner: model, name: "groups") { await model.loadGroups(); return model.failure == nil }
    }
}

/// 046: a teacher's class: names, this month's results, and one behaviour note for the ticked pupils.
struct ClassRosterView: View {
    let model: GroupsModel
    let groupId: String
    var onOpenWeek: (() -> Void)?
    var onAddExtra: (() -> Void)?
    var onNotice: (() -> Void)?
    var onRecite: (() -> Void)?
    var noteService: BehaviourService?
    let onOpenStudent: (String) -> Void

    @State private var listState = MbDataViewState()
    @State private var printing = DirectoryPrintModel()
    @State private var composing: BehaviourComposeModel?
    @State private var toasts = MbToastState()
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    private var view: String { listState.view ?? "all" }
    private var pupils: [Sched.ClassRoster.Pupil] { model.classRoster?.pupils ?? [] }
    private var group: Sched.Group? { model.current?.id == groupId ? model.current : nil }

    var body: some View {
        let counts = model.classRoster?.views ?? [:]
        MbDataView(
            state: $listState,
            rows: pupils.map { pupil in
                MbDataRow(
                    id: pupil.id, title: pupil.name,
                    second: [pupil.absence, pupil.memorization].filter { !$0.isEmpty }.joined(separator: " · "),
                    menu: noteService == nil ? [] : [noteAction { [pupil.id] }]
                )
            },
            total: pupils.count, emptyText: l10n.t("progress-roster-empty"),
            views: [
                MbViewTab(key: "all", label: l10n.t("dv-all"), count: counts["all"] ?? 0),
                MbViewTab(key: "repetition", label: l10n.t("progress-view-repetition"), count: counts["repetition"] ?? 0),
                MbViewTab(key: "absent", label: l10n.t("progress-filter-absent"), count: counts["absent"] ?? 0),
            ],
            searchLabel: l10n.t("groups-student-search"),
            phase: model.classRoster != nil ? .ready : (model.failure == nil ? .loading : .failed),
            onRetry: { Task { await load() } },
            onOpen: { onOpenStudent($0.id) },
            bulk: noteService == nil ? [] : [noteAction { listState.all ? Set(pupils.map(\.id)) : listState.ids }],
            printTitle: l10n.t("groups-roster-title"),
            onPrint: { printed in
                var state = printed
                state.view = view
                Task { await printing.run(model.printSource(groupId: groupId, state: state), title: l10n.t("groups-roster-title")) }
            },
            header: { header }
        )
        .quickLookPreview($printing.document)
        .mbPageTitle(group?.label)
        .task(id: "\(view)|\(listState.q)") { await load() }
        .task { await model.loadHeading(groupId: groupId) }
        .mbBottomSheet(
            isPresented: Binding(get: { composing != nil }, set: { if !$0 { composing = nil } }), title: l10n.t("behaviour-compose-title")
        ) {
            if let composing {
                ComposeSheet(model: composing) { outcome in
                    self.composing = nil
                    if outcome == .sent {
                        listState = listState.leaveSelection()
                        toasts.show(l10n.t("behaviour-compose-sent"))
                    }
                }
            }
        }
        .overlay(alignment: .bottom) { MbToastHost(state: toasts).padding(.bottom, Tokens.Space.s6) }
    }

    @ViewBuilder private var header: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            if let failure = printing.failure { AbsenceProblemBanner(error: failure) }
            if let group {
                Text(verbatim: "\(group.programmeName) · \(group.periodLabel)")
                    .mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
            }
            MbButtonRow(more: extra) {
                if let onOpenWeek { MbButton(l10n.t("subject-timetable-action"), variant: .secondary, size: .wide, action: onOpenWeek) }
                if let onRecite {
                    MbButton(l10n.t("recitation-title"), size: .wide, action: onRecite).accessibilityIdentifier("group.recite")
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.vertical, Tokens.Space.s2)
    }

    private var extra: [MbDataAction] {
        guard group?.archived == false else { return [] }
        return [
            onNotice.map { MbDataAction(label: l10n.t("inbox-notice-to-class"), icon: "pencil", action: $0) },
            onAddExtra.map { MbDataAction(label: l10n.t("extra-add-action"), icon: "plus", action: $0) },
        ].compactMap { $0 }
    }

    private func noteAction(_ ids: @escaping () -> Set<String>) -> MbDataAction {
        MbDataAction(label: l10n.t("behaviour-compose-title"), icon: "pencil") {
            guard let noteService else { return }
            let chosen = ids()
            composing = BehaviourComposeModel.live(noteService, studentIds: pupils.map(\.id).filter(chosen.contains), groupId: groupId)
        }
    }

    private func load() async { await model.loadClassRoster(groupId: groupId, view: view, query: listState.q) }
}
