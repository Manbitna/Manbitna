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
    @State private var model: ExtraTypesModel
    @State private var newLabel = ""
    @State private var renaming: Extra.SessionType?
    @State private var renameText = ""

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    init(model: ExtraTypesModel) { _model = State(initialValue: model) }

    var body: some View {
        SchedPage {
            SchedBody(text: l10n.t("extra-types-lead"))
            FailureBanner(failure: model.failure, onRetry: { Task { await model.load() } }) { model.clearFailure() }
            if let types = model.types {
                MbListCard {
                    ForEach(types) { type in
                        MbListRow(
                            primary: type.label, secondary: type.active ? nil : l10n.t("extra-types-hidden"),
                            showDivider: type.id != types.last?.id, trailingIsAction: true,
                            trailing: {
                                HStack(spacing: Tokens.Space.s1) {
                                    MbIconButton(icon: "pencil", label: l10n.t("extra-types-rename")) {
                                        renameText = type.label
                                        renaming = type
                                    }
                                    MbButton(l10n.t(type.active ? "extra-types-hide" : "extra-types-show"), variant: .quiet) {
                                        Task { await model.setActive(type.id, !type.active) }
                                    }
                                }
                            }
                        )
                    }
                }
                MbTextField(
                    label: l10n.t("extra-types-label"), text: $newLabel,
                    error: newLabel.schedTrimmed.count > ExtraTypesModel.labelLimit ? l10n.t("extra-error-label-length") : nil
                )
                MbButton(l10n.t("extra-types-add"), variant: .secondary, icon: "plus", loading: model.saving,
                         enabled: ExtraTypesModel.validLabel(newLabel)) {
                    Task { if await model.add(newLabel) { newLabel = "" } }
                }
            } else if model.failure == nil {
                MbSkeleton(rows: 5)
            }
        }
        .mbLoad(owner: model) { await model.load(); return model.failure == nil }
        .mbBottomSheet(isPresented: Binding(get: { renaming != nil }, set: { if !$0 { renaming = nil } }), title: l10n.t("extra-types-rename")) {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                MbTextField(
                    label: l10n.t("extra-types-label"), text: $renameText,
                    error: ExtraTypesModel.validLabel(renameText) ? nil : l10n.t("extra-error-label-length")
                )
                MbButton(l10n.t("extra-types-save"), size: .wide, loading: model.saving, enabled: ExtraTypesModel.validLabel(renameText)) {
                    guard let id = renaming?.id else { return }
                    Task { if await model.rename(id, to: renameText) { renaming = nil } }
                }
            }
            .padding(Tokens.Space.s4)
        }
    }
}
