import SwiftUI

// ReleaseQueue (P36; 004 US5). Port of Android `followup/FollowupScreens.kt` `ReleaseQueueScreen`.
// Release shows a submitted register
// to families under the `office_review` policy.

struct ReleaseQueueView: View {
    let setting: AbsencePageSetting
    let onOpenRegister: (String) -> Void
    @State private var model: ReleaseQueueModel

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(service: any OfficeRegistersService, setting: AbsencePageSetting, onOpenRegister: @escaping (String) -> Void) {
        self.setting = setting
        self.onOpenRegister = onOpenRegister
        _model = State(initialValue: ReleaseQueueModel(service: service))
    }

    var body: some View {
        AbsenceScroll {
            if let problem = model.problem { AbsenceProblemBanner(error: problem) { Task { await model.load() } } }
            if model.released {
                MbBanner(kind: .success, text: l10n.t("release-done-toast")).padding(.horizontal, Tokens.Space.s4)
            }
            if !model.loaded {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            } else if model.items.isEmpty && model.problem == nil {
                MbEmptyState(text: l10n.t("release-queue-empty"), icon: "clipboard-check")
            } else {
                ForEach(model.items) { item in row(item, model) }
            }
        }
        .mbLoad(owner: model) { await model.load(); return model.problem == nil }
    }

    /// The date, then the absent, late and present counts as Android writes them.
    private func row(_ item: AwaitingRelease, _ model: ReleaseQueueModel) -> some View {
        let date = LocalDate(iso: item.sessionDate).map {
            formatFullDate($0, language: l10n.language.rawValue, monthNames: setting.monthNames, digits: digits)
        } ?? item.sessionDate
        let counts = isolate(digits.format("\(item.absent)/\(item.late)/\(item.present)"))
        return MbListRow(
            primary: item.groupLabel, secondary: "\(date) · \(counts)", trailingIsAction: true,
            onTap: { onOpenRegister(item.sessionId) }
        ) {
            MbButton(l10n.t("release-action"), loading: model.busyId == item.sessionId, enabled: model.busyId == nil) {
                Task { await model.release(item.sessionId) }
            }
        }
    }
}
