import SwiftUI

/// P17 Campuses. Port of Android `CampusesScreen`: add a campus by name, and archive one with a written
/// reason (an archived campus stays listed, marked, and its records are kept).
struct CampusesView: View {
    let source: any QueueSource
    @State private var model: SettingsModel
    @State private var list = MbDataViewState()
    @State private var newName = ""
    @State private var archiving: SettingsData.Campus?
    @State private var reason = ""

    @Environment(\.l10n) private var l10n

    init(model: SettingsModel, source: any QueueSource) {
        self.source = source
        _model = State(initialValue: model)
    }

    var body: some View {
        LocalRowsView(
            source: source, printPath: "/admin/campuses/print", title: l10n.t("campuses-title"), emptyText: l10n.t("campuses-empty"),
            rows: model.campuses.map { campus in
                MbDataRow(
                    id: campus.id, title: campus.name,
                    chip: campus.archivedAt == nil ? nil : MbDataChip(kind: .neutral, label: l10n.t("campus-archived-badge")),
                    menu: campus.archivedAt == nil ? [MbDataAction(label: l10n.t("action-archive"), icon: "inbox", danger: true) {
                        reason = ""
                        archiving = campus
                    }] : []
                )
            },
            phase: model.campuses.isEmpty && !model.loaded ? (model.failure == nil ? .loading : .failed) : .ready,
            onRetry: { Task { await model.load() } },
            state: $list,
            header: {
                addRow
                if model.failure != nil || model.notice != nil { SettingsOutcome(model: model, ignoring: []) }
            }
        )
        .mbLoad(owner: model) { await model.load(); return model.failure == nil }
        .overlay {
            if let campus = archiving {
                MbDialog(
                    title: l10n.t("campus-archive-confirm", campus.name), message: l10n.t("campus-archive-effect"),
                    confirmLabel: l10n.t("action-archive"), cancelLabel: l10n.t("action-cancel"), destructive: true,
                    reasonRequired: true, reason: $reason, reasonLabel: l10n.t("field-reason-required"),
                    onConfirm: {
                        archiving = nil
                        Task { await model.archiveCampus(id: campus.id, reason: reason) }
                    },
                    onDismiss: { archiving = nil }
                )
            }
        }
    }

    private var addRow: some View {
        HStack(alignment: .bottom, spacing: Tokens.Space.s2) {
            MbTextField(label: l10n.t("campus-name-label"), text: $newName)
            MbButton(
                l10n.t("action-add"), enabled: !newName.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && !model.loading
            ) {
                Task { if await model.addCampus(name: newName) { newName = "" } }
            }
        }
    }
}
