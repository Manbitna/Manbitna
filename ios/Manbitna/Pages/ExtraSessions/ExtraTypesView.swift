import Observation
import SwiftUI

/// The session types of the school (039 FR-005a): every type, active or hidden; rename, add, hide and show. The
/// school keeps 1 to 12 active and answers `extra_types_limit` otherwise, shown as it says.
@MainActor @Observable
final class ExtraTypesModel {
    static let labelLimit = 40

    private(set) var types: [Extra.SessionType]?
    private(set) var failure: APIError?
    private(set) var saving = false
    private let service: any ExtraSessionsService

    init(service: any ExtraSessionsService) { self.service = service }

    static func validLabel(_ text: String) -> Bool { (1...labelLimit).contains(text.schedTrimmed.count) }

    func load() async {
        failure = nil
        do throws(APIError) { types = try await service.types(all: true) } catch { if !Task.isCancelled { failure = error } }
    }

    @discardableResult
    func add(_ label: String) async -> Bool {
        await run { () async throws(APIError) in _ = try await self.service.addType(label: label.schedTrimmed) }
    }

    @discardableResult
    func rename(_ id: String, to label: String) async -> Bool {
        await run { () async throws(APIError) in _ = try await self.service.changeType(id: id, label: label.schedTrimmed, active: nil) }
    }

    func setActive(_ id: String, _ active: Bool) async {
        await run { () async throws(APIError) in _ = try await self.service.changeType(id: id, label: nil, active: active) }
    }

    func clearFailure() { failure = nil }

    private func run(_ work: () async throws(APIError) -> Void) async -> Bool {
        saving = true
        failure = nil
        defer { saving = false }
        do throws(APIError) {
            try await work()
            await load()
            return true
        } catch {
            failure = error
            return false
        }
    }
}

struct ExtraTypesView: View {
    let source: any QueueSource
    @State private var model: ExtraTypesModel
    /// The type being renamed, or an empty id for a new one; nil is closed.
    @State private var editing: String?
    @State private var label = ""
    @State private var list = MbDataViewState()

    @Environment(\.l10n) private var l10n

    init(model: ExtraTypesModel, source: any QueueSource) {
        self.source = source
        _model = State(initialValue: model)
    }

    private var editTitle: String { l10n.t(editing == "" ? "extra-types-add" : "extra-types-rename") }

    var body: some View {
        LocalRowsView(
            source: source, printPath: "/extra-session-types/print", title: l10n.t("extra-types-title"), emptyText: l10n.t("extra-types-empty"),
            rows: (model.types ?? []).map { type in
                MbDataRow(
                    id: type.id, title: type.label, chip: type.active ? nil : MbDataChip(kind: .neutral, label: l10n.t("extra-types-hidden")),
                    menu: [MbDataAction(label: l10n.t(type.active ? "extra-types-hide" : "extra-types-show"), icon: type.active ? "eye-off" : "eye") {
                        Task { await model.setActive(type.id, !type.active) }
                    }]
                )
            },
            phase: model.types != nil ? .ready : model.failure == nil ? .loading : .failed,
            onRetry: { Task { await model.load() } },
            state: $list, onOpen: { id in edit(id, model.types?.first { $0.id == id }?.label ?? "") },
            header: {
                SchedBody(text: l10n.t("extra-types-lead"))
                if editing == nil { FailureBanner(failure: model.failure) { model.clearFailure() } }
            }
        )
        .mbLoad(owner: model) { await model.load(); return model.failure == nil }
        .toolbar { ToolbarItem(placement: .topBarTrailing) { MbIconButton(icon: "plus", label: l10n.t("extra-types-add")) { edit("", "") } } }
        .mbBottomSheet(isPresented: Binding(get: { editing != nil }, set: { if !$0 { editing = nil } }), title: editTitle) {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                FailureBanner(failure: model.failure) { model.clearFailure() }
                MbTextField(
                    label: l10n.t("extra-types-label"), text: $label,
                    error: label.schedTrimmed.count > ExtraTypesModel.labelLimit ? l10n.t("extra-error-label-length") : nil
                )
                MbButton(l10n.t("extra-types-save"), size: .wide, loading: model.saving, enabled: ExtraTypesModel.validLabel(label)) {
                    guard let id = editing else { return }
                    Task { if id.isEmpty ? await model.add(label) : await model.rename(id, to: label) { editing = nil } }
                }
            }
            .padding(Tokens.Space.s4)
        }
    }

    private func edit(_ id: String, _ text: String) {
        model.clearFailure()
        label = text
        editing = id
    }
}
