import SwiftUI

/// P30 Calendar. Port of Android `CalendarScreen`: years and terms, holidays and closures, programmes and
/// rooms, each with the form that adds one. Dates are picked, never typed as `2026-12-04`.
struct CalendarView: View {
    private enum Tab: String, CaseIterable {
        case years, exceptions, programmes, rooms

        var titleKey: String {
            switch self {
            case .years: "calendar-tab-years"
            case .exceptions: "calendar-tab-exceptions"
            case .programmes: "calendar-tab-programmes"
            case .rooms: "calendar-tab-rooms"
            }
        }
    }

    @State private var model: CalendarModel
    let monthNames: String?

    var onOpenRoomWeek: ((String) -> Void)?

    @State private var tab = Tab.years
    @Environment(\.l10n) private var l10n

    init(model: CalendarModel, monthNames: String?, onOpenRoomWeek: ((String) -> Void)? = nil) {
        _model = State(initialValue: model)
        self.monthNames = monthNames
        self.onOpenRoomWeek = onOpenRoomWeek
    }

    var body: some View {
        PageFormatReader(monthNames: monthNames) { format in
            VStack(spacing: 0) {
                MbTabs(tabs: Tab.allCases.map { MbTabItem(id: $0.rawValue, label: l10n.t($0.titleKey)) }, selectedId: tab.rawValue) {
                    tab = Tab(rawValue: $0) ?? .years
                }
                SchedPage {
                    FailureBanner(failure: model.failure, onRetry: { Task { await model.loadAll() } }) { model.clearFailure() }
                    NoticeBanner(text: noticeText, onClose: model.clearNotice)
                    switch tab {
                    case .years: YearsTab(model: model, format: format)
                    case .exceptions: ExceptionsTab(model: model, format: format)
                    case .programmes: ProgrammesTab(model: model, format: format)
                    case .rooms: RoomsTab(model: model, onOpenWeek: onOpenRoomWeek)
                    }
                }
            }
            .mbLoad(owner: model) { await model.loadAll(); return model.failure == nil }
        }
    }

    private var noticeText: String? {
        switch model.notice {
        case .yearAdded: l10n.t("calendar-notice-year-added")
        case .termAdded: l10n.t("calendar-notice-term-added")
        case .exceptionDrafted: l10n.t("calendar-notice-exception-drafted")
        case .programmeAdded: l10n.t("calendar-notice-programme-added")
        case .roomAdded: l10n.t("calendar-notice-room-added")
        case .roomArchived: l10n.t("calendar-notice-room-archived")
        case nil: nil
        }
    }
}

private func statusChip(_ status: String, _ l10n: L10n) -> some View {
    MbStatusChip(
        kind: status == "published" ? .present : status == "draft" ? .late : .neutral,
        label: l10n.t(status == "published" ? "calendar-status-published" : status == "withdrawn" ? "calendar-status-withdrawn" : "calendar-status-draft")
    )
}

private struct YearsTab: View {
    let model: CalendarModel
    let format: PageFormat

    @State private var label = ""
    @State private var starts: LocalDate?
    @State private var ends: LocalDate?
    @Environment(\.l10n) private var l10n

    var body: some View {
        let errors = model.fieldErrors
        ForEach(model.years) { year in
            MbSectionHeader(text: year.label, count: format.t("calendar-range", format.date(year.startsOn), format.date(year.endsOn)))
                .padding(.horizontal, -Tokens.Space.s4)
            VStack(spacing: 0) {
                ForEach(year.terms) { term in
                    MbListRow(
                        primary: term.label,
                        secondary: format.t("calendar-range", format.date(term.startsOn), format.date(term.endsOn))
                    )
                }
            }
            .padding(.horizontal, -Tokens.Space.s4)
            AddTermForm(model: model, year: year, format: format)
        }
        MbSectionHeader(text: l10n.t("calendar-year-add")).padding(.horizontal, -Tokens.Space.s4)
        MbTextField(label: l10n.t("calendar-label"), text: $label, error: errors["label"])
        SchedDateField(label: l10n.t("calendar-first-day"), value: $starts, format: format, error: errors["starts_on"])
        SchedDateField(label: l10n.t("calendar-last-day"), value: $ends, format: format, error: errors["ends_on"])
        MbButton(l10n.t("calendar-year-add"), loading: model.loading, enabled: starts != nil && ends != nil) {
            guard let starts, let ends else { return }
            Task {
                if await model.createYear(label: label.schedTrimmed, startsOn: SchedDates.iso(starts), endsOn: SchedDates.iso(ends)) {
                    label = ""
                    self.starts = nil
                    self.ends = nil
                }
            }
        }
    }
}

private struct AddTermForm: View {
    let model: CalendarModel
    let year: Sched.Year
    let format: PageFormat

    @State private var label = ""
    @State private var starts: LocalDate?
    @State private var ends: LocalDate?
    @Environment(\.l10n) private var l10n

    var body: some View {
        let errors = model.fieldErrors
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbTextField(label: l10n.t("calendar-term-add"), text: $label, error: errors["label"])
            SchedDateField(label: l10n.t("calendar-first-day"), value: $starts, format: format, error: errors["starts_on"])
            SchedDateField(label: l10n.t("calendar-last-day"), value: $ends, format: format, error: errors["ends_on"])
            MbButton(l10n.t("calendar-term-add"), loading: model.loading, enabled: starts != nil && ends != nil) {
                guard let starts, let ends else { return }
                Task {
                    if await model.createTerm(
                        yearId: year.id, label: label.schedTrimmed, startsOn: SchedDates.iso(starts), endsOn: SchedDates.iso(ends)
                    ) {
                        label = ""
                        self.starts = nil
                        self.ends = nil
                    }
                }
            }
        }
    }
}

private struct ExceptionsTab: View {
    let model: CalendarModel
    let format: PageFormat

    @State private var kind = "holiday"
    @State private var label = ""
    @State private var starts: LocalDate?
    @State private var ends: LocalDate?
    @Environment(\.l10n) private var l10n

    var body: some View {
        let errors = model.fieldErrors
        MbFieldMessage(text: l10n.t("calendar-exceptions-help"))
        VStack(spacing: 0) {
            ForEach(model.exceptions) { exception in
                MbListRow(
                    primary: exception.label,
                    secondary: format.t("calendar-range", format.date(exception.startsOn), format.date(exception.endsOn)),
                    trailing: { statusChip(exception.status, l10n) }
                )
            }
        }
        .padding(.horizontal, -Tokens.Space.s4)
        MbSectionHeader(text: l10n.t("calendar-exception-add")).padding(.horizontal, -Tokens.Space.s4)
        MbSegmented(
            options: [
                MbOption(id: "holiday", label: l10n.t("calendar-kind-holiday")),
                MbOption(id: "closure", label: l10n.t("calendar-kind-closure")),
            ],
            selectedId: kind
        ) { kind = $0 }
        MbTextField(label: l10n.t("calendar-label"), text: $label, error: errors["label"])
        SchedDateField(label: l10n.t("calendar-first-day"), value: $starts, format: format, error: errors["starts_on"])
        SchedDateField(label: l10n.t("calendar-last-day"), value: $ends, format: format, error: errors["ends_on"])
        MbButton(l10n.t("calendar-exception-draft"), loading: model.loading, enabled: starts != nil && ends != nil) {
            guard let starts, let ends else { return }
            Task {
                if await model.draftException(
                    kind: kind, label: label.schedTrimmed, startsOn: SchedDates.iso(starts), endsOn: SchedDates.iso(ends)
                ) {
                    label = ""
                    self.starts = nil
                    self.ends = nil
                }
            }
        }
    }
}

private struct ProgrammesTab: View {
    let model: CalendarModel
    let format: PageFormat

    @State private var adding = false
    @Environment(\.l10n) private var l10n

    var body: some View {
        MbSectionHeader(
            text: l10n.t("calendar-programmes-title"), actionLabel: l10n.t("calendar-programme-add"), onAction: { adding = true }
        )
        .padding(.horizontal, -Tokens.Space.s4)
        MbListCard {
            ForEach(model.programmes) { programme in
                MbListRow(
                    primary: programme.name,
                    secondary: programme.teachingDays == nil
                        ? l10n.t("calendar-programme-default")
                        : programme.effectiveTeachingDays.map(format.weekday).joined(separator: "، "),
                    showDivider: programme.id != model.programmes.last?.id,
                    leading: { MbIconTile(icon: "book-open") },
                    trailing: {
                        if !programme.enabled { MbStatusChip(kind: .neutral, label: l10n.t("calendar-programme-disabled")) }
                    }
                )
            }
        }
        .sheet(isPresented: $adding) { ProgrammeForm(model: model, format: format) { adding = false } }
    }
}

/// The programme form of M09, apart from the list: a name, then the school's usual days or seven toggles. Cancel leaves
/// the list as it was. A saved programme cannot be edited here: the school offers no update.
private struct ProgrammeForm: View {
    let model: CalendarModel
    let format: PageFormat
    let onClose: () -> Void

    @State private var name = ""
    @State private var custom = false
    @State private var days = Set<Int>()
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    private var invalid: Bool { name.schedTrimmed.isEmpty || (custom && days.isEmpty) }

    var body: some View {
        let errors = model.fieldErrors
        VStack(spacing: 0) {
            HStack {
                Text(verbatim: l10n.t("calendar-programme-add")).mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                    .accessibilityAddTraits(.isHeader)
                Spacer()
                Button(l10n.t("action-cancel"), action: onClose).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.mainText)
            }
            .padding(Tokens.Space.s4)
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    MbTextField(label: l10n.t("calendar-programme-name"), text: $name, error: errors["name"])
                    MbSegmented(
                        options: [
                            MbOption(id: "usual", label: l10n.t("calendar-programme-default")),
                            MbOption(id: "custom", label: l10n.t("calendar-programme-different-days")),
                        ],
                        selectedId: custom ? "custom" : "usual"
                    ) { custom = $0 == "custom" }
                    if custom {
                        ForEach(scheduleFormWeekdays, id: \.self) { day in
                            MbSwitch(
                                label: format.weekday(day),
                                isOn: Binding(get: { days.contains(day) }, set: { if $0 { days.insert(day) } else { days.remove(day) } })
                            )
                        }
                        if days.isEmpty { MbFieldMessage(text: l10n.t("calendar-programme-days-required"), isError: true) }
                    }
                }
                .padding(Tokens.Space.s4)
            }
            MbHairline()
            MbButton(l10n.t("calendar-programme-save"), size: .wide, loading: model.loading, enabled: !invalid) {
                Task {
                    if await model.createProgramme(name: name.schedTrimmed, teachingDays: custom ? days.sorted() : nil) { onClose() }
                }
            }
            .accessibilityIdentifier("programme.save")
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.raised)
        .presentationDetents([.fraction(0.9)])
    }
}

private struct RoomsTab: View {
    let model: CalendarModel
    var onOpenWeek: ((String) -> Void)?

    @State private var name = ""
    @Environment(\.l10n) private var l10n

    var body: some View {
        let errors = model.fieldErrors
        VStack(spacing: 0) {
            ForEach(model.rooms) { room in
                MbListRow(
                    primary: room.name, trailingIsAction: !room.archived,
                    trailing: {
                        if room.archived {
                            MbStatusChip(kind: .neutral, label: l10n.t("calendar-room-archived"))
                        } else {
                            HStack(spacing: Tokens.Space.s2) {
                                if let onOpenWeek {
                                    MbButton(l10n.t("subject-timetable-action"), variant: .quiet) { onOpenWeek(room.id) }
                                }
                                MbButton(l10n.t("action-archive"), variant: .quiet) { Task { await model.archiveRoom(id: room.id) } }
                            }
                        }
                    }
                )
            }
        }
        .padding(.horizontal, -Tokens.Space.s4)
        MbSectionHeader(text: l10n.t("calendar-room-add")).padding(.horizontal, -Tokens.Space.s4)
        MbTextField(label: l10n.t("calendar-room-name"), text: $name, error: errors["name"])
        MbButton(l10n.t("calendar-room-add"), loading: model.loading, enabled: !name.schedTrimmed.isEmpty) {
            Task { if await model.createRoom(name: name.schedTrimmed) { name = "" } }
        }
    }
}
