import SwiftUI

// Outstanding and ReleaseQueue (P36; 004 US4, US5). Port of Android `followup/FollowupScreens.kt`
// `OutstandingRegistersScreen` and `ReleaseQueueScreen`. A row opens its register; Remind asks the teacher of
// record (one reminder per register per hour, the school refuses a second); Release shows a submitted register
// to families under the `office_review` policy.

struct OutstandingView: View {
    let setting: AbsencePageSetting
    let onOpenRegister: (String) -> Void
    @State private var model: OutstandingModel

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(service: any OfficeRegistersService, setting: AbsencePageSetting, onOpenRegister: @escaping (String) -> Void) {
        self.setting = setting
        self.onOpenRegister = onOpenRegister
        _model = State(initialValue: OutstandingModel(service: service))
    }

    var body: some View {
        AbsenceScroll {
            if let problem = model.problem { AbsenceProblemBanner(error: problem) { Task { await model.load() } } }
            if model.reminded {
                MbBanner(kind: .success, text: l10n.t("outstanding-reminded-toast")).padding(.horizontal, Tokens.Space.s4)
            }
            if !model.loaded {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            } else if model.items.isEmpty && model.problem == nil {
                MbEmptyState(text: l10n.t("outstanding-empty"), icon: "clipboard-check")
            } else {
                ForEach(model.items) { item in row(item, model) }
            }
        }
        .task { await model.load() }
        .refreshable { await model.load() }
    }

    private func row(_ item: OutstandingRegister, _ model: OutstandingModel) -> some View {
        let teacher = item.teacherName ?? l10n.t("schedule-no-teacher")
        let when = OfficeFormat.sessionWhen(
            date: item.sessionDate, start: item.startTime, end: item.endTime, setting: setting,
            language: l10n.language.rawValue, digits: digits
        )
        return MbListRow(
            primary: "\(item.groupLabel) · \(teacher)", secondary: when, trailingIsAction: true,
            onTap: { onOpenRegister(item.sessionId) }
        ) {
            if item.hasTeacher {
                MbButton(l10n.t("outstanding-remind"), variant: .tinted, loading: model.busyId == item.sessionId, enabled: model.busyId == nil) {
                    Task { await model.remind(item.sessionId) }
                }
            }
        }
    }
}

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
        .task { await model.load() }
        .refreshable { await model.load() }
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

enum OfficeFormat {
    /// "Thursday 3 December 08:00–09:30", the clock isolated so it keeps its order in right-to-left text.
    static func sessionWhen(
        date: String, start: String, end: String, setting: AbsencePageSetting, language: String, digits: SchoolDigits
    ) -> String {
        let clock = AbsenceFormat.clock(start, end, digits: digits)
        guard let day = LocalDate(iso: date) else { return "\(isolate(digits.format(date))) \(clock)" }
        return "\(formatDayDate(day, language: language, monthNames: setting.monthNames, digits: digits)) \(clock)"
    }
}
