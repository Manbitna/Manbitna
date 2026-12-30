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
    let source: any QueueSource
    let monthNames: String?

    var onOpenRoomWeek: ((String) -> Void)?
    /// Opens the drafts, chosen and ready to publish (003 FR-025).
    var onPublish: () -> Void
    /// 051: one section alone; nil shows the four as tabs.
    private let section: Tab?

    @State private var tab: Tab
    @Environment(\.l10n) private var l10n

    init(
        model: CalendarModel, source: any QueueSource, monthNames: String?, section: String? = nil,
        onPublish: @escaping () -> Void = {}, onOpenRoomWeek: ((String) -> Void)? = nil
    ) {
        // The row «العطل والإغلاق» is named `closures`.
        let opens = section.flatMap { Tab(rawValue: $0 == "closures" ? "exceptions" : $0) }
        self.section = opens
        _tab = State(initialValue: opens ?? .years)
        _model = State(initialValue: model)
        self.source = source
        self.monthNames = monthNames
        self.onOpenRoomWeek = onOpenRoomWeek
        self.onPublish = onPublish
    }

    var body: some View {
        PageFormatReader(monthNames: monthNames) { format in
            VStack(spacing: 0) {
                if section == nil {
                    MbTabs(tabs: Tab.allCases.map { MbTabItem(id: $0.rawValue, label: l10n.t($0.titleKey)) }, selectedId: tab.rawValue) {
                        tab = Tab(rawValue: $0) ?? .years
                    }
                }
                Group {
                    switch tab {
                    case .years: YearsTab(model: model, source: source, format: format)
                    case .exceptions: ExceptionsTab(model: model, source: source, format: format, onPublish: onPublish)
                    case .programmes: ProgrammesTab(model: model, source: source, format: format)
                    case .rooms: RoomsTab(model: model, source: source, onOpenWeek: onOpenRoomWeek)
                    }
                }
            }
            .mbLoad(owner: model) { await model.loadAll(); return model.failure == nil }
        }
    }
}

/// One of the calendar's lists: the button above it opens the form that adds a row.
private struct CalendarList: View {
    let model: CalendarModel
    let source: any QueueSource
    let path: String
    let title: String
    let emptyText: String
    let addLabel: String
    let rows: [MbDataRow]
    let onAdd: () -> Void
    var onOpen: ((String) -> Void)?

    @State private var list = MbDataViewState()
    @Environment(\.l10n) private var l10n

    var body: some View {
        LocalRowsView(
            source: source, printPath: path, title: title, emptyText: emptyText, rows: rows,
            phase: rows.isEmpty && model.loading ? .loading : .ready, state: $list, onOpen: onOpen,
            header: {
                FailureBanner(failure: model.failure, onRetry: { Task { await model.loadAll() } }) { model.clearFailure() }
                NoticeBanner(text: noticeText, onClose: model.clearNotice)
                MbButton(addLabel, variant: .secondary, icon: "plus") {
                    model.clearFailure()
                    onAdd()
                }
            }
        )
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

/// A name with its first and last day: a year, a term or a holiday.
private struct SpanForm<Extra: View>: View {
    let model: CalendarModel
    let format: PageFormat
    let saveLabel: String
    let save: (_ label: String, _ startsOn: String, _ endsOn: String) async -> Bool
    let onDone: () -> Void
    @ViewBuilder var extra: () -> Extra

    @State private var label = ""
    @State private var starts: LocalDate?
    @State private var ends: LocalDate?
    @Environment(\.l10n) private var l10n

    var body: some View {
        let errors = model.fieldErrors
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            FailureBanner(failure: model.failure) { model.clearFailure() }
            extra()
            MbTextField(label: l10n.t("calendar-label"), text: $label, error: errors["label"])
            SchedDateField(label: l10n.t("calendar-first-day"), value: $starts, format: format, error: errors["starts_on"])
            SchedDateField(label: l10n.t("calendar-last-day"), value: $ends, format: format, error: errors["ends_on"])
            MbButton(saveLabel, size: .wide, loading: model.loading, enabled: starts != nil && ends != nil) {
                guard let starts, let ends else { return }
                Task { if await save(label.schedTrimmed, SchedDates.iso(starts), SchedDates.iso(ends)) { onDone() } }
            }
        }
        .padding(Tokens.Space.s4)
    }
}

private struct YearsTab: View {
    let model: CalendarModel
    let source: any QueueSource
    let format: PageFormat

    /// The year a term is added to, or an empty id for a new year; nil is closed.
    @State private var adding: String?
    @Environment(\.l10n) private var l10n

    private func range(_ from: String, _ to: String) -> String { format.t("calendar-range", format.date(from), format.date(to)) }

    var body: some View {
        let addTerm = l10n.t("calendar-term-add")
        let addYear = l10n.t("calendar-year-add")
        CalendarList(
            model: model, source: source, path: "/academic-years/print", title: l10n.t("calendar-tab-years"),
            emptyText: l10n.t("sched-empty-years"), addLabel: addYear,
            rows: model.years.flatMap { year in
                [MbDataRow(
                    id: year.id, title: year.label, second: range(year.startsOn, year.endsOn),
                    button: MbDataAction(label: addTerm, icon: "plus") { adding = year.id }, day: year.label
                )] + year.terms.map {
                    MbDataRow(id: $0.id, title: $0.label, second: range($0.startsOn, $0.endsOn), day: year.label)
                }
            },
            onAdd: { adding = "" }
        )
        .mbBottomSheet(
            isPresented: Binding(get: { adding != nil }, set: { if !$0 { adding = nil } }), title: adding == "" ? addYear : addTerm
        ) {
            if let year = adding {
                SpanForm(
                    model: model, format: format, saveLabel: year.isEmpty ? addYear : addTerm,
                    save: { label, from, to in
                        year.isEmpty
                            ? await model.createYear(label: label, startsOn: from, endsOn: to)
                            : await model.createTerm(yearId: year, label: label, startsOn: from, endsOn: to)
                    },
                    onDone: { adding = nil }, extra: { EmptyView() }
                )
            }
        }
    }
}

private struct ExceptionsTab: View {
    let model: CalendarModel
    let source: any QueueSource
    let format: PageFormat
    let onPublish: () -> Void

    @State private var adding = false
    @State private var kind = "holiday"
    @Environment(\.l10n) private var l10n

    var body: some View {
        CalendarList(
            model: model, source: source, path: "/calendar-exceptions/print", title: l10n.t("calendar-tab-exceptions"),
            emptyText: l10n.t("sched-empty-exceptions"), addLabel: l10n.t("calendar-exception-add"),
            rows: model.exceptions.map { exception in
                let chip = switch exception.status {
                case "published": MbDataChip(kind: .present, label: l10n.t("calendar-status-published"))
                case "withdrawn": MbDataChip(kind: .neutral, label: l10n.t("calendar-status-withdrawn"))
                default: MbDataChip(kind: .late, label: l10n.t("calendar-status-draft"))
                }
                return MbDataRow(
                    id: exception.id, title: exception.label,
                    second: format.t("calendar-range", format.date(exception.startsOn), format.date(exception.endsOn)), chip: chip,
                    button: exception.status == "draft"
                        ? MbDataAction(label: l10n.t("changes-preview-action"), icon: "check", action: onPublish) : nil
                )
            },
            onAdd: { adding = true }
        )
        .mbBottomSheet(isPresented: $adding, title: l10n.t("calendar-exception-add")) {
            SpanForm(
                model: model, format: format, saveLabel: l10n.t("calendar-exception-draft"),
                save: { await model.draftException(kind: kind, label: $0, startsOn: $1, endsOn: $2) },
                onDone: { adding = false },
                extra: {
                    MbFieldMessage(text: l10n.t("calendar-exceptions-help"))
                    MbSegmented(
                        options: [
                            MbOption(id: "holiday", label: l10n.t("calendar-kind-holiday")),
                            MbOption(id: "closure", label: l10n.t("calendar-kind-closure")),
                        ],
                        selectedId: kind
                    ) { kind = $0 }
                }
            )
        }
    }
}

private struct ProgrammesTab: View {
    let model: CalendarModel
    let source: any QueueSource
    let format: PageFormat

    @State private var adding = false
    @Environment(\.l10n) private var l10n

    var body: some View {
        CalendarList(
            model: model, source: source, path: "/programmes/print", title: l10n.t("calendar-programmes-title"),
            emptyText: l10n.t("sched-empty-programmes"), addLabel: l10n.t("calendar-programme-add"),
            rows: model.programmes.map { programme in
                MbDataRow(
                    id: programme.id, title: programme.name,
                    second: programme.teachingDays == nil
                        ? l10n.t("calendar-programme-default")
                        : programme.effectiveTeachingDays.map(format.weekday).joined(separator: "، "),
                    chip: programme.enabled ? nil : MbDataChip(kind: .neutral, label: l10n.t("calendar-programme-disabled"))
                )
            },
            onAdd: { adding = true }
        )
        .sheet(isPresented: $adding) { ProgrammeForm(model: model, format: format) { adding = false }.mbSheetRoot() }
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
    let source: any QueueSource
    var onOpenWeek: ((String) -> Void)?

    @State private var adding = false
    @State private var name = ""
    @State private var campusId: String?
    @State private var archiving: Sched.Room?
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        CalendarList(
            model: model, source: source, path: "/rooms/print", title: l10n.t("calendar-tab-rooms"),
            emptyText: l10n.t("sched-empty-rooms"), addLabel: l10n.t("calendar-room-add"),
            rows: model.rooms.map { room in
                MbDataRow(
                    id: room.id, title: room.name,
                    chip: room.archived ? MbDataChip(kind: .neutral, label: l10n.t("calendar-room-archived")) : nil,
                    menu: room.archived ? [] : [MbDataAction(label: l10n.t("action-archive"), icon: "inbox") {
                        archiving = room
                    }]
                )
            },
            onAdd: { name = ""; campusId = model.campuses.count == 1 ? model.campuses[0].id : nil; adding = true }, onOpen: onOpenWeek
        )
        // What keeps the room is said before it is archived (003 FR-027); the row itself opens the room's week.
        .mbDialog(
            isPresented: Binding(get: { archiving != nil }, set: { if !$0 { archiving = nil } }),
            title: "\(l10n.t("calendar-room-archive-title")) · \(archiving?.name ?? "")",
            message: (archiving?.futureSessions ?? 0) > 0
                ? digits.format(l10n.t("calendar-room-archive-used", archiving?.futureSessions ?? 0)) : l10n.t("calendar-room-archive-body"),
            confirmLabel: l10n.t("action-archive"), cancelLabel: l10n.t("action-cancel"), destructive: true,
            onConfirm: { [id = archiving?.id] in if let id { Task { await model.archiveRoom(id: id) } } }
        )
        .mbBottomSheet(isPresented: $adding, title: l10n.t("calendar-room-add")) {
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                FailureBanner(failure: model.failure) { model.clearFailure() }
                if !model.campuses.isEmpty {
                    MbSelect(
                        label: l10n.t("calendar-room-campus"), options: model.campuses.map { MbOption(id: $0.id, label: $0.name) },
                        selectedId: campusId, error: model.fieldErrors["campus_id"]
                    ) { campusId = $0 }
                }
                MbTextField(label: l10n.t("calendar-room-name"), text: $name, error: model.fieldErrors["name"])
                MbButton(l10n.t("calendar-room-add"), size: .wide, loading: model.loading, enabled: !name.schedTrimmed.isEmpty) {
                    Task { if await model.createRoom(name: name.schedTrimmed, campusId: campusId) { adding = false } }
                }
            }
            .padding(Tokens.Space.s4)
        }
    }
}
