import SwiftUI

// Teacher absence pages (feature 017 T067; parity P32, P33; 004 US1; 015 FR-013, FR-029, FR-041). Port of
// Android `absence/AbsenceScreens.kt` and `ReportAbsenceScreen.kt`.

/// What a page of this area needs from the shell: its context, the school's calendar settings and the services.
@MainActor
struct AbsenceKit {
    let context: PageContext
    let membershipId: String
    let setting: AbsencePageSetting

    init(_ context: PageContext, membershipId: String) {
        self.context = context
        self.membershipId = membershipId
        setting = AbsencePageSetting(context.app)
    }

    var absences: LiveAbsenceService { .init(client: context.app.api.attendance, membershipId: membershipId) }
    var cover: LiveCoverService { .init(client: context.app.api.attendance, membershipId: membershipId) }
    var staff: LiveAbsenceStaffService { .init(client: context.app.api.scheduling, membershipId: membershipId) }
    var queue: LiveQueueSource { .init(api: context.app.api, membershipId: membershipId) }
    var isOffice: Bool { context.app.access?.office == true }
}

// MARK: - List (P32 MyAbsences)

/// The teacher's own absences.
struct MyAbsencesPage: View {
    let kit: AbsenceKit
    @Environment(\.l10n) private var l10n

    var body: some View {
        RowsView(
            source: kit.queue, path: "my-absences", printPath: "/absences/mine/print", title: l10n.t("absence-my-title"),
            emptyText: l10n.t("absence-empty"),
            header: AnyView(
                MbButton(l10n.t("android-report-my-absence"), icon: "plus", size: .wide) { kit.context.open(SchoolRoute(.ReportMyAbsence)) }
                    .padding(.vertical, Tokens.Space.s3)
            ),
            onOpen: { kit.context.open(SchoolRoute(.MyAbsence, id: $0)) }
        )
    }
}

// MARK: - Detail (P32 MyAbsence, P33 OfficeAbsence)

/// One absence with its affected sessions; the office confirms or withdraws it, the teacher withdraws her own
/// while it is only reported. A refusal is shown beside the action, over the state the school holds now.
struct AbsenceDetailView: View {
    let kit: AbsenceKit
    let absenceId: String
    let canConfirm: Bool
    @State private var model: AbsencesModel
    @State private var withdrawing = false
    @State private var withdrawReason = ""

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.inviter) private var inviter

    init(kit: AbsenceKit, absenceId: String, canConfirm: Bool) {
        self.kit = kit
        self.absenceId = absenceId
        self.canConfirm = canConfirm
        _model = State(initialValue: AbsencesModel(service: kit.absences))
    }

    var body: some View {
        Group {
            // The office's sessions are a data view (046), with the absence above it in the same scroll.
            if canConfirm, let absence = model.detail {
                AffectedSessionsList(
                    source: kit.queue, absence: absence, setting: kit.setting, office: kit.isOffice, open: kit.context.open,
                    header: AnyView(officeHeader(absence)), onRefresh: { await model.loadDetail(absenceId) }
                )
                // Confirming, withdrawing or the last decision changes what the rows offer: read them again.
                .id("\(absence.status)|\(absence.allDecided)")
            } else {
                AbsenceScroll {
                    if let absence = model.detail {
                        summary(absence)
                        if let problem = model.problem { AbsenceProblemBanner(error: problem) }
                        // A report nobody confirmed is still the teacher's to change (FR-043).
                        if absence.status == "reported" {
                            MbButton(l10n.t("action-edit"), variant: .secondary, icon: "pencil", size: .wide) {
                                kit.context.open(SchoolRoute(.ReportMyAbsence, id: absence.id))
                            }
                            .accessibilityIdentifier("absence.edit")
                            .padding(.horizontal, Tokens.Space.s4)
                        }
                        affected(absence)
                        if absence.status == "reported" { withdraw(absence) }
                    } else if let problem = model.problem {
                        AbsenceProblemBanner(error: problem) { Task { await model.loadDetail(absenceId) } }
                    } else {
                        MbSkeleton().padding(.horizontal, Tokens.Space.s4)
                    }
                }
            }
        }
        .mbLoad(id: absenceId, owner: model) { await model.loadDetail(absenceId); return model.problem == nil }
    }

    private func officeHeader(_ absence: AbsenceRecord) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            summary(absence)
            if let problem = model.problem { AbsenceProblemBanner(error: problem) }
            if absence.status != "withdrawn" {
                MbButtonRow {
                    MbButton(l10n.t("absence-action-withdraw"), variant: .danger, size: .wide, loading: model.loading) { withdrawing = true }
                        .accessibilityIdentifier("absence.withdraw")
                    if absence.status == "reported" {
                        MbButton(l10n.t("absence-action-confirm"), size: .wide, loading: model.loading) { Task { await model.confirm(absence.id) } }
                    }
                }
                .padding(.horizontal, Tokens.Space.s4)
                .mbDialog(
                    isPresented: $withdrawing, title: l10n.t("absence-action-withdraw"),
                    message: "\(absence.staff.name) · \(AbsenceFormat.range(absence.startsAt, absence.endsAt, kit.setting, l10n: l10n, digits: digits))",
                    confirmLabel: l10n.t("absence-action-withdraw"), cancelLabel: l10n.t("action-cancel"), destructive: true,
                    reasonRequired: true, reason: $withdrawReason, reasonLabel: l10n.t("absence-field-withdraw-reason"),
                    onConfirm: {
                        Task { if await model.withdraw(absence.id, reason: withdrawReason) {
                            withdrawReason = ""
                            inviter?.toast.show(l10n.t("absence-withdrawn-toast"))
                        } }
                    }
                )
            }
            MbSectionHeader(text: l10n.t("absence-affected-title"), count: digits.format(absence.affectedSessions.count))
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.vertical, Tokens.Space.s4)
        // The data view insets its header; these blocks bring their own inset.
        .padding(.horizontal, -Tokens.Space.s3)
    }

    private func summary(_ absence: AbsenceRecord) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            AbsenceLine(text: absence.staff.name, strong: true)
            AbsenceLine(text: AbsenceFormat.range(absence.startsAt, absence.endsAt, kit.setting, l10n: l10n, digits: digits))
            MbStatusChip(kind: AbsenceWords.statusKind(absence.status), label: AbsenceWords.status(absence.status, l10n))
                .padding(.horizontal, Tokens.Space.s4)
            ForEach(notes(absence), id: \.self) { AbsenceLine(text: $0, muted: true) }
            MbDetails(rows: detailRows(absence)).padding(.horizontal, Tokens.Space.s4)
        }
    }

    /// Who entered and who confirmed the absence, and that it was entered after it began.
    private func notes(_ absence: AbsenceRecord) -> [String] {
        var notes = [absence.onBehalf ? l10n.t("absence-on-behalf-note", absence.reportedBy) : l10n.t("absence-reported-by", absence.reportedBy)]
        if absence.enteredAfterStart { notes.append(l10n.t("absence-entered-late-note")) }
        if let by = absence.confirmedBy, !by.isEmpty { notes.append(l10n.t("absence-confirmed-by", by)) }
        return notes
    }

    private func detailRows(_ absence: AbsenceRecord) -> [MbDetailRow] {
        var rows: [MbDetailRow] = []
        if let reason = absence.reason, !reason.isEmpty { rows.append(MbDetailRow(label: l10n.t("field-reason"), value: reason)) }
        if let late = absence.lateReason, !late.isEmpty {
            rows.append(MbDetailRow(label: l10n.t("absence-field-late-reason"), value: late))
        }
        if let reason = absence.withdrawnReason, !reason.isEmpty {
            rows.append(MbDetailRow(label: l10n.t("absence-field-withdraw-reason"), value: reason))
        }
        return rows
    }

    private func confirmAction(_ absence: AbsenceRecord) -> some View {
        MbButton(l10n.t("absence-action-confirm"), size: .wide, loading: model.loading) { Task { await model.confirm(absence.id) } }
            .padding(.horizontal, Tokens.Space.s4)
    }

    @ViewBuilder private func affected(_ absence: AbsenceRecord) -> some View {
        MbSectionHeader(text: l10n.t("absence-affected-title"), count: digits.format(absence.affectedSessions.count))
        if absence.affectedSessions.isEmpty {
            AbsenceLine(text: l10n.t("absence-affected-empty"), muted: true)
        }
        VStack(spacing: 0) {
            ForEach(absence.affectedSessions) { item in
                MbListRow(
                    primary: item.groupLabel,
                    secondary: AbsenceFormat.session(item, kit.setting, language: l10n.language.rawValue, digits: digits)
                ) {
                    MbStatusChip(kind: AbsenceWords.coverKind(item.state), label: AbsenceWords.cover(item.state, l10n))
                }
            }
        }
    }

    private func withdraw(_ absence: AbsenceRecord) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbButton(l10n.t("absence-action-withdraw"), variant: .danger, size: .wide, loading: model.loading) { withdrawing = true }
                .accessibilityIdentifier("absence.withdraw")
        }
        .mbDialog(
            isPresented: $withdrawing, title: l10n.t("absence-action-withdraw"),
            message: "\(absence.staff.name) · \(AbsenceFormat.range(absence.startsAt, absence.endsAt, kit.setting, l10n: l10n, digits: digits))",
            confirmLabel: l10n.t("absence-action-withdraw"), cancelLabel: l10n.t("action-cancel"), destructive: true,
            reasonRequired: true, reason: $withdrawReason, reasonLabel: l10n.t("absence-field-withdraw-reason"),
            onConfirm: {
                Task { if await model.withdraw(absence.id, reason: withdrawReason) {
                    withdrawReason = ""
                    inviter?.toast.show(l10n.t("absence-withdrawn-toast"))
                } }
            }
        )
        .padding(.horizontal, Tokens.Space.s4)
    }
}

// MARK: - Pick an absent teacher (P33)

/// The office picks the teacher an absence is entered for (a selection of the staff directory).
struct PickAbsentTeacherView: View {
    let kit: AbsenceKit
    @State private var model: AbsenceStaffPickerModel
    @State private var query = ""

    @Environment(\.l10n) private var l10n

    init(kit: AbsenceKit) {
        self.kit = kit
        _model = State(initialValue: AbsenceStaffPickerModel(service: kit.staff))
    }

    var body: some View {
        AbsenceScroll {
            AbsenceHeading(text: l10n.t("absence-field-teacher"))
            MbSearchField(label: l10n.t("staff-search-label"), query: $query, loading: model.loading)
                .padding(.horizontal, Tokens.Space.s4)
            if let problem = model.problem {
                AbsenceProblemBanner(error: problem) { Task { await model.search(query) } }
            }
            if !model.loaded {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            } else if model.choices.isEmpty && model.others.isEmpty && model.problem == nil {
                MbEmptyState(text: l10n.t("staff-title"), icon: "users")
            } else {
                VStack(spacing: 0) {
                    ForEach(model.choices) { choice in row(choice) }
                    if !model.others.isEmpty {
                        MbSectionHeader(text: l10n.t("staff-other-employees"))
                        ForEach(model.others) { choice in row(choice) }
                    }
                }
            }
        }
        .mbLoad(id: query, owner: model) {
            if !query.isEmpty { try? await Task.sleep(for: .milliseconds(300)) }
            guard !Task.isCancelled else { return false }
            await model.search(query)
            return model.problem == nil
        }
    }

    private func row(_ choice: AbsenceStaffChoice) -> some View {
        MbListRow(
            primary: choice.name,
            secondary: [AbsenceWords.staffKind(choice.kind, l10n), choice.title].compactMap { $0 }.joined(separator: " · "),
            onTap: { kit.context.open(SchoolRoute(.ReportTeacherAbsence, id: choice.id)) },
            leading: { MbAvatar(name: choice.name) },
            trailing: {
                if choice.endsOn != nil { MbStatusChip(kind: .neutral, label: l10n.t("staff-leaving-chip")) }
            }
        )
    }
}

// MARK: - Report (P32 ReportMyAbsence, P33 ReportTeacherAbsence)

/// A teacher's own absence, or one the office enters on a teacher's behalf (`staff`). Dates come from the date
/// control and times from the time control, in the school's zone, which the page names. A refusal sits above the button
/// that caused it.
struct ReportAbsenceView: View {
    let kit: AbsenceKit
    let staff: AbsenceStaffRef?
    /// The teacher's own report to change instead of a new one (004 FR-043).
    let editing: AbsenceRecord?
    @State private var model: ReportAbsenceModel
    @State private var span = AbsenceSpan.allDay
    @State private var startDay: LocalDate?
    @State private var endDay: LocalDate?
    @State private var startClock = "08:00"
    @State private var endClock = "12:00"
    @State private var reason = ""
    @State private var lateReason = ""
    @State private var tried = false

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.mbTheme) private var theme

    /// `day` is a date typed in Spotlight (044 FR-013); without it the form starts today.
    init(kit: AbsenceKit, staff: AbsenceStaffRef?, day: LocalDate? = nil, editing: AbsenceRecord? = nil) {
        self.kit = kit
        self.staff = staff
        self.editing = editing
        _model = State(initialValue: ReportAbsenceModel(service: kit.absences))
        let start = day ?? absenceToday(now: Date(), zone: kit.setting.zone)
        _startDay = State(initialValue: start)
        _endDay = State(initialValue: start)
        guard let editing else { return }
        let calendar = absenceCalendar(kit.setting.zone)
        func clock(_ date: Date) -> String {
            let parts = calendar.dateComponents([.hour, .minute], from: date)
            return MbTimeLogic.text(parts.hour ?? 0, parts.minute ?? 0)
        }
        let (from, to) = (clock(editing.startsAt), clock(editing.endsAt))
        let wholeDays = from == "00:00" && to == "00:00"
        // A whole day is kept as midnight to the next midnight.
        let last = wholeDays ? calendar.date(byAdding: .day, value: -1, to: editing.endsAt) ?? editing.endsAt : editing.endsAt
        _span = State(initialValue: wholeDays ? .allDay : .hours)
        _startDay = State(initialValue: LocalDate(editing.startsAt, zone: kit.setting.zone))
        _endDay = State(initialValue: LocalDate(last, zone: kit.setting.zone))
        if !wholeDays {
            _startClock = State(initialValue: from)
            _endClock = State(initialValue: to)
        }
        _reason = State(initialValue: editing.reason ?? "")
    }

    private var window: AbsenceWindow? {
        absenceWindow(
            span: span, startDate: startDay, endDate: endDay, startTime: AbsenceClock(startClock),
            endTime: AbsenceClock(endClock), zone: kit.setting.zone
        )
    }

    private var lateMissing: Bool { model.lateReasonNeeded && !absenceReasonIsValid(lateReason) }

    private var fieldErrors: [String: String] {
        if case .problem(let problem)? = model.problem { problem.errors ?? [:] } else { [:] }
    }

    var body: some View {
        let today = absenceToday(now: Date(), zone: kit.setting.zone)
        let orderError = tried && window == nil ? l10n.t("android-absence-error-order") : nil
        AbsenceScroll {
            if let staff {
                HStack(spacing: Tokens.Space.s2) {
                    Text(verbatim: l10n.t("absence-field-teacher")).mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
                    Text(verbatim: staff.name).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                }
                .padding(.horizontal, Tokens.Space.s4)
            }
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                Text(verbatim: l10n.t("android-absence-span-label")).mbText(theme.type.caption).foregroundStyle(theme.colors.fg)
                MbSegmented(
                    options: [
                        MbOption(id: AbsenceSpan.allDay.rawValue, label: l10n.t("android-absence-all-day")),
                        MbOption(id: AbsenceSpan.hours.rawValue, label: l10n.t("android-absence-hours")),
                    ],
                    selectedId: span.rawValue, onSelect: { span = AbsenceSpan(rawValue: $0) ?? .allDay }
                )
                picker(l10n.t("android-absence-start-date"), startDay, today: today, error: fieldErrors["starts_at"]) { day in
                    startDay = day
                    if let end = endDay, end < day { endDay = day } else if endDay == nil { endDay = day }
                }
                if span == .hours { MbTimePicker(label: l10n.t("android-absence-start-time"), time: $startClock, error: nil) }
                picker(
                    l10n.t("android-absence-end-date"), endDay, today: today,
                    error: fieldErrors["ends_at"] ?? (span == .allDay ? orderError : nil)
                ) { endDay = $0 }
                if span == .hours { MbTimePicker(label: l10n.t("android-absence-end-time"), time: $endClock, error: orderError) }
                MbTextArea(
                    label: l10n.t("absence-field-reason"), text: $reason, maxChars: 280,
                    help: l10n.t("absence-reason-hint"), error: fieldErrors["reason"]
                )
                if model.lateReasonNeeded {
                    MbTextArea(
                        label: l10n.t("absence-field-late-reason"), text: $lateReason, maxChars: 280,
                        help: l10n.t("absence-late-reason-hint"),
                        error: fieldErrors["late_reason"] ?? (tried && lateMissing ? l10n.t("android-absence-error-late-reason") : nil),
                        required: true
                    )
                }
                if let problem = model.problem { problemBanner(problem) }
                MbButton(l10n.t(editing != nil ? "absence-action-save" : staff != nil ? "absence-record" : "absence-action-report"), size: .wide, loading: model.submitting) { submit() }
            }
            .padding(.horizontal, Tokens.Space.s4)
        }
    }

    private func picker(
        _ label: String, _ value: LocalDate?, today: LocalDate, error: String?, onChange: @escaping (LocalDate) -> Void
    ) -> some View {
        MbDatePicker(
            label: label, value: value, today: today, firstDayOfWeek: 1, weekendDays: kit.setting.weekendDays,
            monthStyle: MonthStyle(setting: kit.setting.monthNames), showHijri: kit.setting.showHijri, error: error,
            onChange: onChange
        )
    }

    @ViewBuilder private func problemBanner(_ problem: APIError) -> some View {
        if case .problem(let refusal) = problem, refusal.code == "absence_overlaps", let existing = refusal.existingAbsenceId {
            MbBanner(
                kind: .error, text: AbsenceWords.message(problem, l10n), actionLabel: l10n.t("action-open"),
                onAction: { kit.context.open(SchoolRoute(staff == nil ? .MyAbsence : .OfficeAbsence, id: existing)) }
            )
        } else {
            MbBanner(kind: .error, text: AbsenceWords.message(problem, l10n))
        }
    }

    private func submit() {
        tried = true
        guard let ready = window, !lateMissing else { return }
        Task {
            guard await model.submit(staffId: staff?.id, window: ready, reason: reason, lateReason: lateReason, absenceId: editing?.id),
                  let id = model.created?.id else { return }
            kit.context.back()
            guard editing == nil else { return }
            kit.context.open(SchoolRoute(staff == nil ? .MyAbsence : .OfficeAbsence, id: id))
        }
    }
}
