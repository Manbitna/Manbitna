import SwiftUI

// Time-limited platform support grants (feature 017 T061; parity P18 Support; 001 US7, FR-021, FR-022, FR-025;
// 015 FR-039, FR-041). Port of Android `admin/support/SupportGrantsScreen.kt` and `CreateSupportGrantForm.kt`.

/// The grants the school gave platform operators. Granting access is a form that takes the page (015 FR-041): the
/// window is chosen in the school's time zone, and a refusal leaves the form as it was.
struct SupportView: View {
    let kit: AdminKit
    @State private var model: SupportModel
    @State private var creating = false
    @State private var revokeTarget: Admin.SupportGrant?
    @State private var revoking = false
    @State private var reason = ""

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(kit: AdminKit) {
        self.kit = kit
        _model = State(initialValue: SupportModel(service: kit.service))
    }

    var body: some View {
        if creating {
            CreateSupportGrantForm(kit: kit, model: model) {
                model.clearCreateFailure()
                creating = false
            } onCreated: {
                creating = false
            }
        } else {
            list
        }
    }

    private var list: some View {
        SchedPage {
            HStack(spacing: Tokens.Space.s2) {
                SchedHeading(text: l10n.t("support-title")).frame(maxWidth: .infinity, alignment: .leading)
                MbButton(l10n.t("support-submit")) {
                    model.clearNotice()
                    model.clearCreateFailure()
                    creating = true
                }
            }
            SchedBody(text: l10n.t("support-intro"))
            NoticeBanner(text: AdminWords.grantsNotice(model.notice, l10n), onClose: model.clearNotice)
            AdminFailure(failure: model.failure, onRetry: { Task { await model.load() } }, onClose: { model.failure = nil })
            if !model.answered && model.failure == nil {
                MbSkeleton()
            } else if model.grants.isEmpty && model.failure == nil && !model.loading {
                MbEmptyState(text: l10n.t("support-empty"), icon: "shield-check")
                    .frame(maxWidth: .infinity, minHeight: 240)
            }
            ForEach(model.grants) { grant in card(grant) }
        }
        .mbLoad(owner: model) { await model.load(); return model.failure == nil }
        .mbDialog(
            isPresented: $revoking, title: l10n.t("support-revoke"), message: revokeTarget?.operatorName ?? "",
            confirmLabel: l10n.t("action-confirm"), destructive: true, reasonRequired: true, reason: $reason
        ) {
            if let grant = revokeTarget { Task { await model.revoke(id: grant.id, reason: reason) } }
        }
    }

    private func card(_ grant: Admin.SupportGrant) -> some View {
        // The window as moments in the school's language, zone and digits, not as ISO text.
        let language = l10n.language.rawValue
        let start = AbsenceFormat.moment(grant.startsAt, kit.setting, language: language, digits: digits)
        let end = AbsenceFormat.moment(grant.endsAt, kit.setting, language: language, digits: digits)
        return AdminCard {
            AdminText(text: grant.operatorName, style: .title)
            AdminText(text: grant.purpose)
            AdminText(text: "\(start) → \(end)", style: .small, muted: true)
            AdminText(text: AdminWords.supportStatus(grant.status, l10n), style: .small, muted: true)
            if grant.status == "active" {
                MbButton(l10n.t("support-revoke"), variant: .quiet) {
                    reason = ""
                    revokeTarget = grant
                    revoking = true
                }
            }
        }
    }
}

/// Lets a school allow one platform operator to read its records for a limited time (001 FR-021).
///
/// The window is chosen on calendars and clocks in the school's own time zone, never typed as ISO instants. The
/// form is not closed by the request: while it is out, and after the school refuses it, everything entered is still
/// here, the school's sentence is shown beside the button and its explanation of a field beside that field. The
/// seven-day limit and every other check stay with the school, which rechecks each grant; the form only states it.
private struct CreateSupportGrantForm: View {
    let kit: AdminKit
    let model: SupportModel
    let onCancel: () -> Void
    let onCreated: () -> Void

    @State private var operatorEmail = ""
    @State private var purpose = ""
    @State private var startDay: LocalDate?
    @State private var startClock: String
    @State private var endDay: LocalDate?
    @State private var endClock: String

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(kit: AdminKit, model: SupportModel, onCancel: @escaping () -> Void, onCreated: @escaping () -> Void) {
        self.kit = kit
        self.model = model
        self.onCancel = onCancel
        self.onCreated = onCreated
        let first = defaultSupportWindow(now: Date(), zone: kit.setting.zone)
        _startDay = State(initialValue: first.startDay)
        _startClock = State(initialValue: first.startClock.text)
        _endDay = State(initialValue: first.endDay)
        _endClock = State(initialValue: first.endClock.text)
    }

    private var zone: TimeZone { kit.setting.zone }

    var body: some View {
        let today = absenceToday(now: Date(), zone: zone)
        let startChoice = supportClockChoice(day: startDay, clock: AbsenceClock(startClock), zone: zone)
        let endChoice = supportClockChoice(day: endDay, clock: AbsenceClock(endClock), zone: zone)
        let window = supportWindow(
            startDay: startDay, startClock: AbsenceClock(startClock), endDay: endDay, endClock: AbsenceClock(endClock), zone: zone
        )
        // A time the school's clocks skip or repeat that day names no single moment. It is never moved or guessed:
        // the person is asked to choose another time, and the form cannot be sent meanwhile.
        let unclear = l10n.t("android-support-time-unclear")
        let orderError = l10n.t("support-error-window")
        let timeOptions = AbsenceClock.quarterHours.map { MbOption(id: $0.text, label: digits.format($0.text)) }
        // The school's explanation of each field it refused, in the person's language.
        let refused = model.createFailure.flatMap { failure -> [String: String]? in
            if case .problem(let problem) = failure { problem.errors } else { nil }
        } ?? [:]
        SchedPage {
            SchedHeading(text: l10n.t("support-submit"))
            SchedBody(text: l10n.t("support-max-hint"))
            MbTextField(
                label: l10n.t("support-operator-label"), text: $operatorEmail, kind: .ltr,
                error: refused["operator_email"] ?? refused["operator"]
            )
            MbTextArea(label: l10n.t("support-purpose-label"), text: $purpose, error: refused["purpose"])
            picker(l10n.t("support-starts-label"), startDay, today: today, error: refused["starts_at"]) { day in
                startDay = day
                if let end = endDay, end < day { endDay = day } else if endDay == nil { endDay = day }
            }
            time(l10n.t("android-absence-start-time"), $startClock, options: timeOptions, error: startChoice.isUnclear ? unclear : nil)
            picker(l10n.t("support-ends-label"), endDay, today: today, error: refused["ends_at"]) { endDay = $0 }
            time(
                l10n.t("android-absence-end-time"), $endClock, options: timeOptions,
                error: endChoice.isUnclear ? unclear
                    // Only the order is checked here, so a mistake is seen at once; the school checks the rest.
                    : window == nil && startChoice.isAt && endChoice.isAt ? orderError : nil
            )
            SchedBody(text: l10n.t("android-absence-zone-note", AdminWords.zoneLabel(zone, l10n, digits)))
            // The outcome of the request sits right above the button that made it.
            AdminFailure(failure: model.createFailure, showFields: false)
            MbButton(
                l10n.t("support-submit"), size: .wide, loading: model.creating,
                enabled: operatorEmail.adminNilIfBlank != nil && purpose.isAdminReason && window != nil
            ) {
                guard let window, let email = operatorEmail.adminNilIfBlank, let why = purpose.adminNilIfBlank else { return }
                Task { if await model.create(operatorEmail: email, purpose: why, window: window) { onCreated() } }
            }
            MbButton(l10n.t("action-cancel"), variant: .secondary, size: .wide, enabled: !model.creating, action: onCancel)
        }
    }

    private func picker(
        _ label: String, _ value: LocalDate?, today: LocalDate, error: String?, onChange: @escaping (LocalDate) -> Void
    ) -> some View {
        MbDatePicker(
            label: label, value: value, today: today, weekendDays: kit.setting.weekendDays,
            monthStyle: MonthStyle(setting: kit.setting.monthNames),
            showHijri: kit.setting.showHijri, error: error, onChange: onChange
        )
    }

    private func time(_ label: String, _ value: Binding<String>, options: [MbOption], error: String?) -> some View {
        MbSelect(label: label, options: options, selectedId: value.wrappedValue, error: error) { value.wrappedValue = $0 }
    }
}

private extension ClockChoice {
    var isUnclear: Bool { if case .unclear = self { true } else { false } }
    var isAt: Bool { if case .at = self { true } else { false } }
}
