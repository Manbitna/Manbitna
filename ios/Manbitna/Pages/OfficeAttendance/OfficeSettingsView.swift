import SwiftUI

// AttendanceSettings (P35; 004 US1, US7). Port of Android `admin/attendance/AttendanceSettingsScreen.kt`: the mode
// the school runs (read only, changed in the school settings), the cover coordinator, and the four values the
// office changes: family visibility, correction window, daily cutoff and per-session grace.

struct OfficeSettingsView: View {
    @State private var model: OfficeSettingsModel

    @Environment(\.l10n) private var l10n

    init(service: any OfficeSettingsService) {
        _model = State(initialValue: OfficeSettingsModel(service: service))
    }

    var body: some View {
        AbsenceScroll {
            if let settings = model.settings {
                OfficeSettingsForm(settings: settings, model: model)
            } else if let problem = model.problem {
                AbsenceProblemBanner(error: problem) { Task { await model.load() } }
            } else {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            }
        }
        .mbLoad(owner: model) { await model.load(); return model.problem == nil }
    }
}

private struct OfficeSettingsForm: View {
    let settings: OfficeAttendanceSettings
    let model: OfficeSettingsModel
    @State private var draft: OfficeSettingsDraft

    @Environment(\.l10n) private var l10n

    @Environment(\.schoolDigits) private var digits

    init(settings: OfficeAttendanceSettings, model: OfficeSettingsModel) {
        self.settings = settings
        self.model = model
        _draft = State(initialValue: OfficeSettingsDraft(settings))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            AbsenceLine(
                text: l10n.t(settings.attendanceMode == "daily" ? "attendance-settings-mode-daily" : "attendance-settings-mode-per-session"),
                strong: true
            )
            AbsenceLine(text: l10n.t("attendance-settings-mode-note"), muted: true)
            AbsenceLine(
                text: settings.coordinatorName.map { l10n.t("attendance-settings-coordinator-current", $0) }
                    ?? l10n.t("attendance-settings-coordinator-none"),
                muted: true
            )
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                MbSelect(
                    label: l10n.t("attendance-settings-release-label"),
                    options: [
                        MbOption(id: "on_submission", label: l10n.t("attendance-settings-release-on-submission")),
                        MbOption(id: "office_review", label: l10n.t("attendance-settings-release-office-review")),
                    ],
                    selectedId: draft.releasePolicy
                ) { draft.releasePolicy = $0 }
                MbTextField(
                    label: l10n.t("attendance-settings-window-label"), text: $draft.windowDays, kind: .number,
                    error: error(.window, "attendance-settings-error-window", OfficeSettingsDraft.windowRange)
                )
                MbTimePicker(label: l10n.t("attendance-settings-cutoff-label"), time: $draft.cutoff)
                MbTextField(
                    label: l10n.t("attendance-settings-grace-label"), text: $draft.graceMinutes, kind: .number,
                    error: error(.grace, "attendance-settings-error-grace", OfficeSettingsDraft.graceRange)
                )
                AbsenceLine(text: l10n.t("attendance-settings-check-in-title"), muted: true)
                MbSwitch(label: l10n.t("attendance-settings-self-check-in"), isOn: $draft.selfCheckIn)
                MbSwitch(label: l10n.t("attendance-settings-arrival-notifications"), isOn: $draft.arrivalNotifications)
                MbTextField(
                    label: l10n.t("attendance-settings-check-in-lead"), text: $draft.leadMinutes, kind: .number,
                    error: error(.lead, "attendance-settings-error-check-in-lead", OfficeSettingsDraft.leadRange)
                )
                // Right above the button that caused it (015 FR-042).
                if let problem = model.problem { AbsenceProblemBanner(error: problem).padding(.horizontal, -Tokens.Space.s4) }
                if model.saved { MbBanner(kind: .success, text: l10n.t("attendance-settings-saved")) }
                MbButton(l10n.t("attendance-settings-save"), size: .wide, loading: model.saving, enabled: !model.saving) {
                    Task { await model.save(draft) }
                }
            }
            .padding(.horizontal, Tokens.Space.s4)
        }
    }

    private func error(_ field: OfficeSettingsDraft.Invalid, _ key: String, _ range: ClosedRange<Int>) -> String? {
        model.invalid.contains(field) ? l10n.t(key, digits.format(range.lowerBound), digits.format(range.upperBound)) : nil
    }
}
