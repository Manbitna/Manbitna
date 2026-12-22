import SwiftUI

/// P17 Campuses. Port of Android `CampusesScreen`: add a campus by name, and archive one with a written
/// reason (an archived campus stays listed, marked, and its records are kept).
struct CampusesView: View {
    @State private var model: SettingsModel
    @State private var newName = ""
    @State private var archiving: SettingsData.Campus?
    @State private var reason = ""

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    init(model: SettingsModel) {
        _model = State(initialValue: model)
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                addRow
                if model.failure != nil {
                    SettingsOutcome(model: model, ignoring: [], retry: model.loaded ? nil : { Task { await model.load() } })
                } else if model.notice != nil {
                    SettingsOutcome(model: model, ignoring: [])
                }
                if model.campuses.isEmpty {
                    if model.loaded && !model.loading {
                        MbEmptyState(text: l10n.t("campuses-empty"), icon: "school")
                    } else if model.failure == nil {
                        MbSkeleton(rows: 3)
                    }
                }
                ForEach(model.campuses) { campus in row(campus) }
            }
            .padding(.horizontal, Tokens.Space.s4)
            .padding(.vertical, Tokens.Space.s3)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .background(theme.colors.bg)
        .scrollDismissesKeyboard(.interactively)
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

    private func row(_ campus: SettingsData.Campus) -> some View {
        let shape = RoundedRectangle(cornerRadius: theme.radius.panel)
        return HStack(spacing: Tokens.Space.s3) {
            VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                Text(verbatim: campus.name).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                if campus.archivedAt != nil {
                    MbStatusChip(kind: .neutral, label: l10n.t("campus-archived-badge"))
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if campus.archivedAt == nil {
                MbButton(l10n.t("action-archive"), variant: .quiet, enabled: !model.loading) {
                    reason = ""
                    archiving = campus
                }
            }
        }
        .padding(Tokens.Space.s4)
        .background(theme.colors.surface, in: shape)
        .overlay(shape.strokeBorder(theme.colors.line, lineWidth: Tokens.Size.hair))
    }
}
