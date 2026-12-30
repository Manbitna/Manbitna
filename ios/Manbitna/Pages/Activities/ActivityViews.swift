import QuickLook
import SwiftUI

/// The state of an activity as the list and its page chip it.
@MainActor
private func stateChip(_ state: String, unanswered: Int?, _ l10n: L10n) -> MbDataChip {
    switch state {
    case "draft": MbDataChip(kind: .neutral, label: l10n.t("activities-state-draft"))
    case "past": MbDataChip(kind: .neutral, label: l10n.t("activities-state-past"))
    case "cancelled": MbDataChip(kind: .absent, label: l10n.t("activities-state-cancelled"))
    default:
        (unanswered ?? 0) > 0
            ? MbDataChip(kind: .late, label: l10n.t("activities-state-waiting"))
            : MbDataChip(kind: .present, label: l10n.t("activities-state-published"))
    }
}

/// The activities on the data view (046), with the add sheet (047 US1).
struct ActivitiesListView: View {
    let service: any ActivitiesService
    let monthNames: String?
    let open: (SchoolRoute) -> Void

    @State private var data: MbDataList<ActWire.ActivitySummary>
    @State private var adding = false
    @State private var created: (id: String, published: Bool)?
    @State private var proposing: String?
    @State private var failure: APIError?
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(service: any ActivitiesService, monthNames: String?, open: @escaping (SchoolRoute) -> Void) {
        self.service = service
        self.monthNames = monthNames
        self.open = open
        _data = State(initialValue: MbDataList { query, _ in try await service.list(query) })
    }

    var body: some View {
        VStack(spacing: 0) {
            if let failure {
                MbBanner(kind: .error, text: failure.userMessage(l10n)).padding(.horizontal, Tokens.Space.s4)
            }
            MbDataListView(
                list: data, rows: data.page.items.map(row), emptyText: l10n.t("activities-empty"), views: views,
                searchLabel: l10n.t("activities-search"),
                onOpen: { open(SchoolRoute(.Activities, id: $0.id)) },
                onFailure: { failure = $0 as? APIError },
                title: l10n.t("activities-title"),
                document: { [service] state throws(APIError) in try await service.printList(state) }
            )
        }
        .background(theme.colors.bg)
        .toolbar { ToolbarItem(placement: .topBarTrailing) { MbIconButton(icon: "plus", label: l10n.t("activities-new")) { adding = true } } }
        .sheet(isPresented: $adding, onDismiss: added) {
            ActivityFormView(service: service, existing: nil) { id, published in
                created = (id, published)
                adding = false
                Task { await data.load() }
            }
            .environment(\.mbTheme, theme).environment(\.l10n, l10n).environment(\.schoolDigits, digits)
            .mbSheetRoot()
        }
        .sheet(
            isPresented: Binding(get: { proposing != nil }, set: { if !$0 { proposing = nil } }),
            onDismiss: { if let id = created?.id { created = nil; open(SchoolRoute(.Activities, id: id)) } }
        ) {
            if let proposing {
                NextStepsView(service: service, activityId: proposing) { self.proposing = nil }
                    .environment(\.mbTheme, theme).environment(\.l10n, l10n).environment(\.schoolDigits, digits)
                    .mbSheetRoot()
            }
        }
    }

    /// One sheet at a time: the next steps open once the form is gone, the activity once they are.
    private func added() {
        guard let new = created else { return }
        if new.published { proposing = new.id } else { created = nil; open(SchoolRoute(.Activities, id: new.id)) }
    }

    private var views: [MbViewTab] {
        data.page.views.map { view in
            let key = switch view.key {
            case "drafts": "activities-view-drafts"
            case "past": "activities-view-past"
            default: "activities-view-upcoming"
            }
            return MbViewTab(key: view.key, label: l10n.t(key), count: view.count)
        }
    }

    private func row(_ item: ActWire.ActivitySummary) -> MbDataRow {
        let day = LocalDate(iso: item.day).map {
            formatSessionDay($0, language: l10n.language.rawValue, monthNames: monthNames, digits: digits)
        } ?? item.day
        let confirmed = item.state == "draft" ? nil : item.agreed.map {
            l10n.t("activities-confirmed-of", isolate(digits.format($0)), isolate(digits.format(item.invited)))
        }
        return MbDataRow(
            id: item.id, title: item.name,
            second: [day, item.place, confirmed].compactMap { $0 }.joined(separator: " · "),
            chip: stateChip(item.state, unanswered: item.unanswered, l10n)
        )
    }
}

/// What the person typed in the activity form.
struct ActivityDraft: Equatable {
    var name = ""
    var place = ""
    var day: LocalDate?
    var starts = ""
    var ends = ""
    var summary = ""
    var bring = ""
    var consent = true
    var replyBy: LocalDate?
    var groups: Set<String> = []
    var students: Set<String> = []
    var supervisors: Set<String> = []

    /// The fields of the school's refusal that an edit answers, so their messages leave.
    func edited(since old: ActivityDraft) -> Set<String> {
        var keys: Set<String> = []
        if name != old.name { keys.insert("name") }
        if place != old.place { keys.insert("place") }
        if day != old.day { keys.insert("day") }
        // A new start can put the end right.
        if starts != old.starts { keys.formUnion(["starts", "ends"]) }
        if ends != old.ends { keys.insert("ends") }
        if summary != old.summary { keys.insert("description") }
        if bring != old.bring { keys.insert("bring") }
        if consent != old.consent || replyBy != old.replyBy { keys.insert("reply_by") }
        if groups != old.groups || students != old.students { keys.insert("students") }
        if supervisors != old.supervisors { keys.insert("supervisors") }
        return keys
    }
}

/// One page to prepare an activity (FR-002 to FR-005), as a sheet that never drops what was typed without asking.
struct ActivityFormView: View {
    let service: any ActivitiesService
    let existing: ActWire.Activity?
    /// The activity's id, and whether this send published it.
    let done: (String, Bool) -> Void

    /// One id for one new activity: a second send after a lost answer creates nothing twice.
    @State private var clientId = UUID().uuidString.lowercased()
    @State private var created = false
    @State private var draft = ActivityDraft()
    /// The draft as the form opened.
    @State private var untouched = ActivityDraft()
    @State private var leaving = false
    @State private var studentQuery = ""
    @State private var supervisorQuery = ""
    @State private var options: ActWire.ActivityOptions?
    @State private var errors: [String: String] = [:]
    @State private var failure: String?
    @State private var saving = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.dismiss) private var dismiss

    private var published: Bool { existing?.state == "published" }
    private var dirty: Bool { draft != untouched }

    var body: some View {
        NavigationStack {
            form
                .navigationTitle(l10n.t(existing == nil ? "activities-new" : "activities-edit"))
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button(l10n.t("action-close")) { if dirty { leaving = true } else { dismiss() } }
                            .accessibilityIdentifier("activities.close")
                    }
                }
        }
        .interactiveDismissDisabled(dirty)
        .mbDialog(
            isPresented: $leaving, title: l10n.t("activities-leave-title"), message: "",
            confirmLabel: l10n.t("activities-leave-discard"), cancelLabel: l10n.t("activities-leave-keep"), destructive: true,
            onConfirm: { dismiss() }
        )
        .onChange(of: draft) { old, new in
            for key in new.edited(since: old) { errors[key] = nil }
        }
    }

    private var form: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if published { MbBanner(kind: .info, text: l10n.t("activities-edit-published-help")) }
                MbTextField(label: l10n.t("activities-name"), text: $draft.name, error: errors["name"], required: true)
                MbTextField(label: l10n.t("activities-place"), text: $draft.place, error: errors["place"], required: true)
                MbDatePicker(label: l10n.t("activities-day"), value: draft.day, error: errors["day"], onChange: { draft.day = $0 })
                MbTimePicker(label: l10n.t("activities-starts"), time: $draft.starts, error: errors["starts"], required: true)
                MbTimePicker(label: l10n.t("activities-ends"), time: $draft.ends, error: errors["ends"], required: true)
                MbTextArea(label: l10n.t("activities-description"), text: $draft.summary, maxChars: 2000, error: errors["description"])
                MbTextArea(label: l10n.t("activities-bring"), text: $draft.bring, maxChars: 280, error: errors["bring"])
                if let options { people(options) } else { MbSkeleton(rows: 3) }
                MbSectionHeader(text: l10n.t("activities-section-replies")).padding(.horizontal, -Tokens.Space.s4)
                MbCheckbox(label: l10n.t("activities-consent-required"), isOn: $draft.consent)
                Text(verbatim: l10n.t("activities-consent-help")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                if draft.consent {
                    MbDatePicker(label: l10n.t("activities-reply-by"), value: draft.replyBy, error: errors["reply_by"], onChange: { draft.replyBy = $0 })
                }
                if !errors.isEmpty { MbBanner(kind: .error, text: l10n.t("activities-error-check")) }
                if let failure { MbBanner(kind: .error, text: failure) }
                if published {
                    MbButton(l10n.t("activities-save-changes"), size: .wide, loading: saving) { Task { await send(publish: false) } }
                } else {
                    MbButtonRow {
                        MbButton(l10n.t("activities-save-draft"), variant: .secondary, size: .wide, enabled: !saving) { Task { await send(publish: false) } }
                        MbButton(l10n.t("activities-publish"), size: .wide, loading: saving) { Task { await send(publish: true) } }
                            .accessibilityIdentifier("activities.publish")
                    }
                }
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        // A form: filled once, never again on a return or a pull (028 FR-036, FR-037).
        .mbLoad(refreshable: false) { () async -> Void in
            fill()
            do throws(APIError) { options = try await service.options() } catch { failure = error.userMessage(l10n) }
        }
    }

    @ViewBuilder private func people(_ options: ActWire.ActivityOptions) -> some View {
        MbSectionHeader(text: l10n.t("activities-section-students"), count: draft.students.isEmpty ? nil : digits.format(draft.students.count)).padding(.horizontal, -Tokens.Space.s4)
        if let error = errors["students"] { MbBanner(kind: .error, text: error) }
        ForEach(options.groups, id: \.id) { group in
            MbCheckbox(label: "\(group.label) · \(isolate(digits.format(group.students)))", isOn: chosen($draft.groups, group.id))
        }
        MbSearchField(label: l10n.t("activities-search-students"), query: $studentQuery)
        // A school's pupils are many: the chosen ones, and those the search finds.
        ForEach(options.students.filter { listed($0.id, $0.name, draft.students, studentQuery) }, id: \.id) { student in
            MbCheckbox(label: [student.name, student.group].filter { !$0.isEmpty }.joined(separator: " · "), isOn: chosen($draft.students, student.id))
        }
        MbSectionHeader(text: l10n.t("activities-section-supervisors"), count: draft.supervisors.isEmpty ? nil : digits.format(draft.supervisors.count)).padding(.horizontal, -Tokens.Space.s4)
        if let error = errors["supervisors"] { MbBanner(kind: .error, text: error) }
        MbSearchField(label: l10n.t("activities-search-supervisors"), query: $supervisorQuery)
        ForEach(options.supervisors.filter { listed($0.personId, $0.name, draft.supervisors, supervisorQuery) }, id: \.personId) { person in
            MbCheckbox(label: "\(person.name) · \(person.kindLabel)", isOn: chosen($draft.supervisors, person.personId))
        }
    }

    private func listed(_ id: String, _ name: String, _ chosen: Set<String>, _ query: String) -> Bool {
        chosen.contains(id) || (!query.trimmingCharacters(in: .whitespaces).isEmpty && ArabicSearch.matches(name, query))
    }

    private func chosen(_ set: Binding<Set<String>>, _ id: String) -> Binding<Bool> {
        Binding(get: { set.wrappedValue.contains(id) }, set: { on in
            if on { set.wrappedValue.insert(id) } else { set.wrappedValue.remove(id) }
        })
    }

    private func fill() {
        guard let existing, !created else { return }
        (clientId, created) = (existing.id, true)
        draft = ActivityDraft(
            name: existing.name, place: existing.place, day: LocalDate(iso: existing.day), starts: existing.starts, ends: existing.ends,
            summary: existing.description ?? "", bring: existing.bring ?? "", consent: existing.consentRequired,
            replyBy: existing.replyBy.flatMap { LocalDate(iso: $0) }, students: Set(existing.students.map(\.studentId)),
            supervisors: Set(existing.supervisors.map(\.personId))
        )
        untouched = draft
    }

    private func send(publish: Bool) async {
        func iso(_ date: LocalDate?) -> String? { date.map { String(format: "%04d-%02d-%02d", $0.year, $0.month, $0.day) } }
        let input = ActWire.ActivityInput(
            clientId: clientId, name: draft.name, place: draft.place, day: iso(draft.day) ?? "", starts: draft.starts, ends: draft.ends,
            description: draft.summary, bring: draft.bring, consentRequired: draft.consent, replyBy: draft.consent ? iso(draft.replyBy) : nil,
            groupIds: Array(draft.groups), studentIds: Array(draft.students), supervisors: draft.supervisors.map { .init(personId: $0) }
        )
        (saving, errors, failure) = (true, [:], nil)
        defer { saving = false }
        do throws(APIError) {
            _ = created ? try await service.update(clientId, input) : try await service.create(input)
            created = true
            if publish { try await service.publish(clientId) }
            done(clientId, publish)
        } catch {
            if case .problem(let problem) = error, let fields = problem.errors, !fields.isEmpty { errors = fields } else {
                failure = error.userMessage(l10n)
            }
        }
    }
}

/// One activity: its students with their answers, its supervisors and its details (US1, US3).
struct ActivityPageView: View {
    let service: any ActivitiesService
    let activityId: String
    let canPhones: Bool
    let monthNames: String?
    let back: () -> Void
    let open: (SchoolRoute) -> Void

    @State private var loaded: ActWire.Activity?
    @State private var failure: String?
    @State private var sent: String?
    @State private var tab = "students"
    @State private var answers = "all"
    @State private var query = ""
    @State private var editing = false
    @State private var publishedByForm = false
    @State private var proposing = false
    @State private var discarding = false
    @State private var cancelling = false
    @State private var printSheet = false
    @State private var recording: ActWire.ActivityStudent?
    @State private var printing = DirectoryPrintModel()
    @State private var printInvited = false
    @State private var printPhones = false
    @WrittenDates private var dates
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let failure { MbBanner(kind: .error, text: failure) }
                if let printFailure = printing.failure { MbBanner(kind: .error, text: printFailure.userMessage(l10n)) }
                if let loaded { page(loaded) } else if failure == nil { MbSkeleton(rows: 4) }
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        .mbLoad { await load() }
        .quickLookPreview($printing.document)
        .sheet(isPresented: $editing, onDismiss: { if publishedByForm { (publishedByForm, proposing) = (false, true) } }) {
            if let loaded {
                ActivityFormView(service: service, existing: loaded) { _, published in
                    (publishedByForm, editing) = (published, false)
                    if loaded.state == "published" { sent = l10n.t("activities-notice-changed") }
                    Task { await load() }
                }
                    .environment(\.mbTheme, theme).environment(\.l10n, l10n).environment(\.schoolDigits, digits)
                    .mbSheetRoot()
            }
        }
        .sheet(isPresented: $proposing, onDismiss: { Task { await load() } }) {
            NextStepsView(service: service, activityId: activityId) { proposing = false }
                .environment(\.mbTheme, theme).environment(\.l10n, l10n).environment(\.schoolDigits, digits)
                .mbSheetRoot()
        }
        .sheet(isPresented: $cancelling) {
            CancelActivityView(service: service, activityId: activityId) {
                (cancelling, sent) = (false, l10n.t("activities-notice-cancelled"))
                Task { await load() }
            }
            .environment(\.mbTheme, theme).environment(\.l10n, l10n).mbSheetRoot()
        }
        .sheet(isPresented: $printSheet) { printOptions.environment(\.mbTheme, theme).environment(\.l10n, l10n).mbSheetRoot() }
        .sheet(isPresented: Binding(get: { recording != nil }, set: { if !$0 { recording = nil } })) {
            if let recording, let loaded {
                ActivityAnswerView(
                    service: service, activity: loaded, student: recording,
                    manageGuardians: { self.recording = nil; open(Presence.familyTab(studentId: recording.studentId)) }
                ) {
                    self.recording = nil
                    Task { await load() }
                }
                .environment(\.mbTheme, theme).environment(\.l10n, l10n).environment(\.schoolDigits, digits)
                .mbSheetRoot()
            }
        }
        .overlay {
            if discarding {
                MbDialog(
                    title: l10n.t("activities-discard"), message: l10n.t("activities-discard-effect"),
                    confirmLabel: l10n.t("activities-discard"), destructive: true,
                    onConfirm: { discarding = false; Task { await discard() } },
                    onDismiss: { discarding = false }
                )
            }
        }
    }

    private func dayText(_ iso: String) -> String {
        LocalDate(iso: iso).map { formatSessionDay($0, language: l10n.language.rawValue, monthNames: monthNames, digits: digits) } ?? iso
    }

    @ViewBuilder private func page(_ a: ActWire.Activity) -> some View {
        let chip = stateChip(a.state, unanswered: a.unanswered, l10n)
        Text(verbatim: a.name).mbText(theme.type.title).foregroundStyle(theme.colors.fg)
        let time = timeRange(a.starts, a.ends, digits)
        Text(verbatim: "\(dayText(a.day)) · \(time) · \(a.place)")
            .mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
        MbStatusChip(kind: chip.kind, label: chip.label)
        if let reason = a.cancelReason { MbBanner(kind: .warning, text: l10n.t("activities-cancelled-banner", reason)) }
        if let sent { MbBanner(kind: .success, text: sent) }
        if a.state == "draft" { MbBanner(kind: .info, text: l10n.t("activities-draft-banner")) }
        actions(a)
        MbTabs(
            tabs: [
                MbTabItem(id: "students", label: "\(l10n.t("activities-tab-students")) \(digits.format(a.invited))"),
                MbTabItem(id: "supervisors", label: "\(l10n.t("activities-tab-supervisors")) \(digits.format(a.supervisors.count))"),
                MbTabItem(id: "conversation", label: l10n.t("activities-tab-conversation")),
                MbTabItem(id: "details", label: l10n.t("activities-tab-details")),
            ],
            selectedId: tab
        ) { tab = $0 }
        switch tab {
        case "students": studentList(a)
        case "supervisors": supervisorList(a)
        case "conversation": groupList(a)
        default:
            MbDetails(rows: [
                MbDetailRow(label: l10n.t("activities-day"), value: dayText(a.day)),
                MbDetailRow(label: l10n.t("activities-time"), value: timeRange(a.starts, a.ends, digits), ltrValue: true),
                MbDetailRow(label: l10n.t("activities-place"), value: a.place),
                a.description.map { MbDetailRow(label: l10n.t("activities-description"), value: $0) },
                a.bring.map { MbDetailRow(label: l10n.t("activities-bring"), value: $0) },
                MbDetailRow(
                    label: l10n.t("activities-consent"),
                    value: a.replyBy.map { l10n.t("activities-reply-before", dayText($0)) } ?? l10n.t("activities-not-asked")
                ),
            ].compactMap { $0 })
        }
    }

    /// Editing beside what the activity waits for; the rest, and anything destructive, behind «⋮».
    private func actions(_ a: ActWire.Activity) -> some View {
        let draft = a.state == "draft"
        let remind = {
            _ = Task {
                await act { () async throws(APIError) in
                    sent = digits.format(l10n.t("activities-notice-reminded", try await service.remind(activityId, studentId: nil)))
                }
            }
        }
        var more: [MbDataAction] = []
        if a.canInvite == true && a.canRemind == true { more.append(MbDataAction(label: l10n.t("activities-remind"), icon: "bell", action: remind)) }
        if draft { more.append(MbDataAction(label: l10n.t("activities-discard"), icon: "trash-2", danger: true) { discarding = true }) }
        if a.canChange == true { more.append(MbDataAction(label: l10n.t("activities-cancel"), icon: "x", danger: true) { cancelling = true }) }
        return MbButtonRow(more: more) {
            if draft || a.canChange == true {
                MbButton(l10n.t("activities-edit"), variant: .secondary, size: .wide) { editing = true }
            }
            if draft {
                MbButton(l10n.t("activities-publish"), size: .wide) {
                    Task {
                        await act { () async throws(APIError) in
                            try await service.publish(activityId)
                            proposing = true
                        }
                    }
                }
            } else if a.canInvite == true {
                MbButton(l10n.t("activities-invite"), size: .wide) {
                    Task {
                        await act { () async throws(APIError) in
                            sent = digits.format(l10n.t("activities-notice-invited", try await service.invite(activityId)))
                        }
                    }
                }
            } else if a.canRemind == true {
                MbButton(l10n.t("activities-remind"), variant: .tinted, icon: "bell", size: .wide, action: remind)
            }
        }
    }

    @ViewBuilder private func studentList(_ a: ActWire.Activity) -> some View {
        if a.consentRequired {
            let count = { (answer: String) in a.students.filter { $0.answer == answer }.count }
            MbViewTabs(
                views: [
                    MbViewTab(key: "all", label: l10n.t("activities-view-all"), count: a.students.count),
                    MbViewTab(key: "agree", label: l10n.t("activities-answer-agreed"), count: count("agree")),
                    MbViewTab(key: "decline", label: l10n.t("activities-answer-declined"), count: count("decline")),
                    MbViewTab(key: "none", label: l10n.t("activities-answer-none"), count: count("none")),
                ],
                selected: answers
            ) { answers = $0 }
        }
        HStack(alignment: .bottom) {
            MbSearchField(label: l10n.t("activities-search-students"), query: $query)
            MbIconButton(icon: "printer", label: l10n.t("activities-print")) { printSheet = true }.disabled(printing.busy)
        }
        let found = a.students.filter { (answers == "all" || $0.answer == answers) && (query.isEmpty || ArabicSearch.matches($0.name, query)) }
        if found.isEmpty { MbEmptyState(text: l10n.t("activities-no-students")) }
        ForEach(found, id: \.studentId) { student in
            let chip = answerChip(student.answer, l10n)
            let who = student.noGuardian ? l10n.t("activities-no-guardian") : student.adult ? l10n.t("activities-adult") : student.guardian
            MbListRow(
                primary: student.name,
                secondary: [student.birthDate.map(dates.date), student.group.isEmpty ? nil : student.group, who].compactMap { $0 }.joined(separator: " · "),
                onTap: { recording = student }, trailing: { MbStatusChip(kind: chip.kind, label: chip.label) }
            )
        }
    }

    @ViewBuilder private func supervisorList(_ a: ActWire.Activity) -> some View {
        if a.supervisors.contains(where: { !$0.clashLabels.isEmpty }) { MbBanner(kind: .warning, text: l10n.t("activities-clash-banner")) }
        if a.canAsk == true {
            MbButton(l10n.t("activities-ask"), icon: "bell", size: .wide) {
                Task {
                    await act { () async throws(APIError) in
                        sent = digits.format(l10n.t("activities-notice-asked", try await service.ask(activityId)))
                    }
                }
            }
        }
        if a.supervisors.isEmpty { MbEmptyState(text: l10n.t("activities-no-supervisors")) }
        ForEach(a.supervisors, id: \.id) { person in
            let clash = person.clashLabels.isEmpty
                ? nil : "\(l10n.t("activities-clash")) \(isolate(digits.format(person.clashLabels.joined(separator: "، "))))"
            let chip: MbDataChip = switch person.reply {
            case "accepted": MbDataChip(kind: .present, label: l10n.t("activities-reply-accepted"))
            case "declined": MbDataChip(kind: .absent, label: l10n.t("activities-reply-declined"))
            default: person.asked == false
                ? MbDataChip(kind: .neutral, label: l10n.t("activities-reply-not-asked"))
                : MbDataChip(kind: .unmarked, label: l10n.t("activities-reply-none"))
            }
            MbListRow(
                primary: person.name, secondary: [person.kindLabel, clash].compactMap { $0 }.joined(separator: " · "),
                trailing: { MbStatusChip(kind: chip.kind, label: chip.label) }
            )
            WriteButton(id: person.personId, audience: .staff)
            if a.state == "published" {
                MbButtonRow {
                    if person.reply != "declined" {
                        MbButton(l10n.t("activities-reply-record-decline"), variant: .secondary, size: .wide) { record(person.id, false) }
                    }
                    if person.reply != "accepted" {
                        MbButton(l10n.t("activities-reply-record-accept"), variant: .secondary, size: .wide) { record(person.id, true) }
                    }
                }
            }
        }
    }

    @ViewBuilder private func groupList(_ a: ActWire.Activity) -> some View {
        let groups = a.groups ?? []
        let missing = a.newGroups ?? []
        if a.chatEnabled == false { MbBanner(kind: .info, text: l10n.t("activities-group-chat-off")) }
        if groups.isEmpty && missing.isEmpty && a.chatEnabled != false { MbEmptyState(text: l10n.t("activities-group-none")) }
        ForEach(groups, id: \.conversationId) { group in
            MbListRow(
                primary: l10n.t(group.kind == "supervisors" ? "activities-group-supervisors" : "activities-group-families"),
                secondary: digits.format(l10n.t("activities-group-members", group.members)),
                onTap: { open(SchoolRoute(.ConversationDetail, id: group.conversationId)) }
            )
        }
        ForEach(missing, id: \.self) { kind in
            MbButton(
                l10n.t(kind == "supervisors" ? "activities-next-group-supervisors" : "activities-next-group-families"),
                variant: .secondary, size: .wide
            ) {
                Task { await act { () async throws(APIError) in try await service.createGroup(activityId, kind: kind) } }
            }
        }
    }

    private func record(_ supervisorId: String, _ accepted: Bool) {
        Task {
            await act { () async throws(APIError) in
                try await service.recordReply(activityId, .init(clientId: UUID().uuidString.lowercased(), supervisorId: supervisorId, accepted: accepted))
                sent = l10n.t("activities-notice-answered")
            }
        }
    }

    private var printOptions: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                MbRadioGroup(
                    legend: l10n.t("activities-print-who"),
                    options: [
                        MbOption(id: "participants", label: l10n.t("activities-print-participants")),
                        MbOption(id: "invited", label: l10n.t("activities-print-invited")),
                    ],
                    selectedId: printInvited ? "invited" : "participants"
                ) { printInvited = $0 == "invited" }
                if canPhones { MbCheckbox(label: l10n.t("activities-print-phones"), isOn: $printPhones) }
                MbButton(l10n.t("activities-print"), size: .wide) {
                    printSheet = false
                    let (invited, phones) = (printInvited, printPhones)
                    Task {
                        await printing.run(
                            ListPrint { [service, activityId] () async throws(APIError) -> Data in
                                try await service.printActivity(activityId, invited: invited, phones: phones)
                            },
                            title: l10n.t("activities-print-title")
                        )
                    }
                }
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
    }

    private func load() async {
        do throws(APIError) { loaded = try await service.activity(activityId); failure = nil } catch { failure = error.userMessage(l10n) }
    }

    private func discard() async {
        do throws(APIError) {
            try await service.discard(activityId)
            back()
        } catch {
            failure = activityFailure(error, l10n)
        }
    }

    private func act(_ work: () async throws(APIError) -> Void) async {
        do throws(APIError) {
            try await work()
            await load()
        } catch {
            failure = activityFailure(error, l10n)
        }
    }
}

/// Cancelling asks for the reason first: it is what everyone invited or asked reads (047 US6).
private struct CancelActivityView: View {
    let service: any ActivitiesService
    let activityId: String
    let done: () -> Void

    @State private var reason = ""
    @State private var failure: String?
    @State private var saving = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                Text(verbatim: l10n.t("activities-cancel")).mbText(theme.type.title).foregroundStyle(theme.colors.fg)
                Text(verbatim: l10n.t("activities-cancel-effect")).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
                MbTextArea(label: l10n.t("activities-cancel-reason"), text: $reason, maxChars: 280)
                if let failure { MbBanner(kind: .error, text: failure) }
                MbButton(
                    l10n.t("activities-cancel"), variant: .dangerFill, size: .wide, loading: saving,
                    enabled: !reason.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && !saving
                ) { Task { await send() } }
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
    }

    private func send() async {
        (saving, failure) = (true, nil)
        defer { saving = false }
        do throws(APIError) {
            try await service.cancel(activityId, reason: reason)
            done()
        } catch {
            failure = activityFailure(error, l10n)
        }
    }
}

/// The step proposed after publishing: nothing is sent until «send», and «later» leaves it all.
private struct NextStepsView: View {
    let service: any ActivitiesService
    let activityId: String
    let close: () -> Void

    @State private var steps: ActWire.NextSteps?
    @State private var invite = true
    @State private var ask = true
    @State private var supervisors = true
    /// Off unless the person wants it: it puts families in one room (FR-020).
    @State private var families = false
    @State private var sending = false
    @State private var failure: String?
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                Text(verbatim: l10n.t("activities-next-title")).mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                if let failure { MbBanner(kind: .error, text: failure) }
                if let steps { choices(steps) } else if failure == nil { MbSkeleton(rows: 3) }
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        .task {
            do throws(APIError) { steps = try await service.nextSteps(activityId) } catch { failure = error.userMessage(l10n) }
        }
    }

    @ViewBuilder private func choices(_ found: ActWire.NextSteps) -> some View {
        if found.invite == 0 && found.ask == 0 && !found.supervisorsGroup && !found.familiesGroup {
            MbEmptyState(text: l10n.t("activities-next-nothing"))
            MbButton(l10n.t("activities-next-later"), variant: .secondary, size: .wide, action: close)
        } else {
            if found.invite > 0 {
                MbCheckbox(label: digits.format(l10n.t("activities-next-invite", found.invite)), isOn: $invite)
                without(found.inviteUnreachable)
            }
            if found.ask > 0 {
                MbCheckbox(label: digits.format(l10n.t("activities-next-ask", found.ask)), isOn: $ask)
                without(found.askUnreachable)
            }
            if found.supervisorsGroup { MbCheckbox(label: l10n.t("activities-next-group-supervisors"), isOn: $supervisors) }
            if found.familiesGroup {
                MbCheckbox(label: l10n.t("activities-next-group-families"), isOn: $families)
                Text(verbatim: l10n.t("activities-next-group-families-help")).mbText(theme.type.caption).foregroundStyle(theme.colors.fg2)
            }
            MbButtonRow {
                MbButton(l10n.t("activities-next-later"), variant: .secondary, size: .wide, enabled: !sending, action: close)
                MbButton(l10n.t("activities-next-send"), size: .wide, loading: sending) { Task { await send(found) } }
            }
        }
    }

    @ViewBuilder private func without(_ count: Int) -> some View {
        if count > 0 {
            Text(verbatim: digits.format(l10n.t("activities-next-without-app", count))).mbText(theme.type.caption).foregroundStyle(theme.colors.fg2)
        }
    }

    private func send(_ found: ActWire.NextSteps) async {
        sending = true
        defer { sending = false }
        do throws(APIError) {
            try await service.runNext(activityId, .init(
                invite: invite && found.invite > 0, ask: ask && found.ask > 0,
                supervisorsGroup: supervisors && found.supervisorsGroup, familiesGroup: families && found.familiesGroup
            ))
            close()
        } catch {
            failure = activityFailure(error, l10n)
        }
    }
}

@MainActor
private func answerChip(_ answer: String, _ l10n: L10n) -> MbDataChip {
    switch answer {
    case "agree": MbDataChip(kind: .present, label: l10n.t("activities-answer-agreed"))
    case "decline": MbDataChip(kind: .absent, label: l10n.t("activities-answer-declined"))
    case "not_asked": MbDataChip(kind: .neutral, label: l10n.t("activities-not-asked"))
    default: MbDataChip(kind: .unmarked, label: l10n.t("activities-answer-none"))
    }
}

/// One family's line: who to call, what they said, and the office's record of it (FR-012).
struct ActivityAnswerView: View {
    let service: any ActivitiesService
    let activity: ActWire.Activity
    let student: ActWire.ActivityStudent
    /// The pupil's family tab, where a guardian is added or verified (FR-033).
    let manageGuardians: () -> Void
    let done: () -> Void

    @State private var clientId = UUID().uuidString.lowercased()
    @State private var answer: String?
    @State private var guardian: String?
    @State private var channel = "phone"
    @State private var note = ""
    @State private var failure: String?
    @State private var saving = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.openURL) private var openURL

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                Text(verbatim: student.name).mbText(theme.type.title).foregroundStyle(theme.colors.fg)
                ForEach(student.guardians.filter { $0.phone != nil }, id: \.id) { person in
                    MbButton(l10n.t("activities-call", person.name), variant: .secondary, icon: "phone", size: .wide) {
                        if let url = SchoolContact.dialURL(person.phone ?? "") { openURL(url) }
                    }
                }
                if student.noGuardian {
                    Text(verbatim: l10n.t("activities-no-guardian")).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
                    MbButton(l10n.t("presence-manage-guardians"), variant: .secondary, size: .wide, action: manageGuardians)
                }
                let chip = answerChip(student.answer, l10n)
                MbStatusChip(kind: chip.kind, label: chip.label)
                if activity.canRemind == true && student.invited == true && student.answer == "none" {
                    MbButton(l10n.t("activities-remind-one"), variant: .tinted, icon: "bell", size: .wide) { Task { await remind() } }
                    if let failure, !activity.canRecord { MbBanner(kind: .error, text: failure) }
                }
                if let said = student.note { Text(verbatim: said).mbText(theme.type.body).foregroundStyle(theme.colors.fg) }
                if activity.canRecord { form }
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        .onAppear { if guardian == nil { guardian = student.guardians.first?.id } }
    }

    @ViewBuilder private var form: some View {
        MbRadioGroup(
            legend: l10n.t("activities-col-answer"),
            options: [MbOption(id: "agree", label: l10n.t("activities-answer-agree")), MbOption(id: "decline", label: l10n.t("activities-answer-decline"))],
            selectedId: answer
        ) { answer = $0 }
        if !student.adult && !student.guardians.isEmpty {
            MbRadioGroup(legend: l10n.t("activities-col-guardian"), options: student.guardians.map { MbOption(id: $0.id, label: $0.name) }, selectedId: guardian) {
                guardian = $0
            }
        }
        MbRadioGroup(
            legend: l10n.t("activities-channel"),
            options: [MbOption(id: "phone", label: l10n.t("activities-channel-phone")), MbOption(id: "desk", label: l10n.t("activities-channel-desk"))],
            selectedId: channel
        ) { channel = $0 }
        MbTextArea(label: l10n.t("activities-note"), text: $note, maxChars: 280, help: l10n.t("activities-note-help"))
        if let failure { MbBanner(kind: .error, text: failure) }
        MbButton(l10n.t("activities-save"), size: .wide, loading: saving, enabled: answer != nil) { Task { await save() } }
    }

    private func remind() async {
        do throws(APIError) {
            _ = try await service.remind(activity.id, studentId: student.studentId)
            done()
        } catch {
            failure = activityFailure(error, l10n)
        }
    }

    private func save() async {
        guard let answer else { return }
        saving = true
        defer { saving = false }
        do throws(APIError) {
            try await service.record(activity.id, .init(
                clientId: clientId, studentId: student.studentId, answer: answer,
                note: note, guardianId: student.adult ? nil : guardian, channel: channel
            ))
            done()
        } catch {
            failure = activityFailure(error, l10n)
        }
    }
}

@MainActor
enum ActivitiesPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard let id = context.app.context?.membershipId else { return nil }
        let service = LiveActivitiesService(client: context.app.api.activities, membershipId: id)
        let monthNames = context.app.context?.school.monthNames
        // The guardian's side: an invitation is a child item, so it opens on that route (005 FR-033).
        if context.route.page == .ChildItem, context.route.relatedId == ActivityInvitation.itemType, let noticeId = context.route.id {
            return AnyView(FamilyActivityPage(service: service, noticeId: noticeId, monthNames: monthNames))
        }
        if context.route.page == .Supervision, let activityId = context.route.id {
            return AnyView(SupervisionPage(service: service, activityId: activityId, monthNames: monthNames))
        }
        guard context.route.page == .Activities else { return nil }
        // As Inventory: the page is the list, and with an id one activity.
        if let activityId = context.route.id {
            return AnyView(ActivityPageView(
                service: service, activityId: activityId, canPhones: context.app.access?.contacts ?? false,
                monthNames: monthNames, back: context.back, open: context.open
            ))
        }
        return AnyView(ActivitiesListView(service: service, monthNames: monthNames, open: context.open))
    }
}
