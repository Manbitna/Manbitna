import SwiftUI
import Conversations031

/// The screen a Spotlight target opens, or nil when this app has none.
func spotlightRoute(_ target: SpotlightTarget, role: String) -> SchoolRoute? {
    let id = target.id
    let query = target.query
    let date = query["date"]
    func with(_ page: SchoolPage) -> SchoolRoute? { id.map { SchoolRoute(page, id: $0) } }
    func keeping(_ keys: String...) -> [String: String] { query.filter { keys.contains($0.key) } }
    switch target.screen {
    case "page":
        // 051: a section of the calendar is named by the page id.
        if let id = target.page, ["years", "closures", "programmes", "rooms"].contains(id) { return SchoolRoute(.Calendar, relatedId: id) }
        if target.page == "inbox-settings" { return SchoolRoute(.Inbox, relatedId: "settings") }
        return spotlightPage(target.page, role: role).map { SchoolRoute($0) }
    // Stage 2 (FR-014): the pupil highlighted and the mark suggested; opening records nothing.
    case "register": return id.map { SchoolRoute(.Register, id: $0, prefill: keeping("student", "mark")) }
    case "student", "student_guardians": return with(.StudentRecord)
    case "student_attendance": return with(.PupilAttendance)
    case "family_progress", "student_progress": return with(.StudentProgress)
    case "family_attendance": return SchoolRoute(.FamilyAttendance, id: id)
    case "family_week": return SchoolRoute(.FamilyWeek, id: id, date: date)
    case "student_timetable": return id.map { SchoolRoute(.SubjectWeek, id: $0, relatedId: "student", date: date) }
    // Stage 2 (FR-013, FR-016, FR-017): each destination opens with the typed value filled in, nothing saved.
    case "session_change": return id.map { SchoolRoute(.Changes, id: $0, date: date) }
    case "session_cancellation": return id.map { SchoolRoute(.SessionCancellation, id: $0, date: date) }
    case "cover_options":
        guard let id, let absence = query["absence"], let date else { return nil }
        return SchoolRoute(.CoverOptions, id: id, relatedId: absence, date: date)
    case "report_absence": return query["staff"].map { SchoolRoute(.ReportTeacherAbsence, id: $0, date: date, prefill: keeping("staffName")) }
    case "payment_new": return id.map { SchoolRoute(.RecordPayment, id: $0, prefill: keeping("amount")) }
    case "compose": return SchoolRoute(.Inbox, relatedId: "compose", prefill: keeping("groups", "recipients", "student"))
    case "child": return with(.ChildProfile)
    case "guardian": return with(.GuardianRecord)
    // A teacher's timetable on a typed date: the week holding it, that day selected (FR-013).
    case "staff_member": return date.map { day in id.map { SchoolRoute(.SubjectWeek, id: $0, relatedId: "teacher", date: day) } } ?? with(.StaffDetail)
    case "group": return with(.GroupDetail)
    case "payer": return with(.TuitionPayer)
    case "payers": return SchoolRoute(.Tuition)
    case "statement": return SchoolRoute(.Statement)
    case "enquiry": return SchoolRoute(.Enquiry, id: id)
    case "enrol_student": return SchoolRoute(.Enrol)
    case "presence_compose": return with(.PresenceCompose)
    case "presence_group": return with(.PresenceGroup)
    // 066: the office's day, on the group or teacher named; a new lesson also opens its form.
    case "new_lesson", "office_week": return SchoolRoute(.Week, date: date, prefill: query)
    case "extra_session_form": return SchoolRoute(.ExtraSessionForm, relatedId: id)
    case "paper_print": return SchoolRoute(.Paper, prefill: ["print": "1"])
    case "paper_sheets": return SchoolRoute(.Paper)
    default: return nil
    }
}

/// Whether tapping the row leads anywhere (044 FR-053). The school checks access; a row of another of the person's
/// roles is only asked for a screen.
func spotlightOpens(_ row: SpotlightRow, role: String, allows: (SchoolPage) -> Bool, writesNotes: Bool) -> Bool {
    // A task that still asks for its record, and a record that only opens its tasks.
    guard row.needs == nil, let target = row.target else { return true }
    if target.screen == "behaviour_compose" { return target.id != nil && (writesNotes || row.membershipId != nil) }
    if target.screen.hasPrefix("write_") { return target.id != nil }
    guard let route = spotlightRoute(target, role: role) else { return false }
    return row.membershipId != nil || allows(route.page)
}

/// The app page behind a navigation id of the server (`places.rs`).
private func spotlightPage(_ id: String?, role: String) -> SchoolPage? {
    switch id {
    case "inbox": .Inbox
    case "profile": .OwnStudentProfile
    case "today", "sessions": .Today
    case "my-week": role == "teacher" ? .Week : .FamilyWeek
    case "timetable", "group-week": .Timetables
    case "groups", "my-groups": .Groups
    case "notification-center": .NotificationCenter
    case "conversations": .Conversations
    case "suggestions": .Suggestions
    case "behaviour-notes": .BehaviourNotes
    case "my-behaviour-notes": .MyBehaviourNotes
    case "calendar": .Calendar
    case "activities": .Activities
    case "late-registers": .Outstanding
    case "children-timetable": .FamilyWeek
    case "attendance": .FamilyAttendance
    case "students": .Students
    case "staff": .Staff
    case "my-record": .OwnStaff
    case "people": .PeopleAdmin
    case "employees": .Employees
    case "inventory": .Inventory
    case "tuition": .Tuition
    case "pay": .Statement
    case "settings": .Settings
    case "admin": .Admin
    case "changes": .Timetables
    case "guardians": .Guardians
    case "absent": .AbsentPupils
    case "cover": .CoverDesk
    case "release": .ReleaseQueue
    case "sheets": .Paper
    case "registers": .Registers
    case "my-absences": .MyAbsences
    case "campuses": .Campuses
    case "grants": .Grants
    case "support": .Support
    case "audit": .Audit
    case "attendance-settings": .AttendanceSettings
    default: nil
    }
}

/// Spotlight (044): one field over records, tasks and pages. A row only opens a page or a form, it never
/// saves or sends (FR-014).
struct SpotlightView: View {
    @Environment(\.writer) private var writer
    @State var model: SpotlightModel
    let role: String
    let allows: (SchoolPage) -> Bool
    let open: (SchoolRoute) -> Void
    let notes: BehaviourService?
    /// Switches to the row's role, then opens it (FR-023).
    var openAs: (SpotlightHandoff) -> Void = { _ in }
    /// The note form a switch of role was made for.
    var resume: SpotlightTarget?
    var resumed: () -> Void = {}

    @State private var composing: BehaviourComposeModel?
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.dismiss) private var dismiss
    @Environment(\.inviter) private var inviter

    /// When the keyboard went away; nil while the field holds it.
    @State private var keyboardGone: Date?
    @State private var atTop = true
    @State private var mayPullClosed: Bool?

    var body: some View {
        VStack(spacing: 0) {
            GeometryReader { area in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    if model.stale {
                        MbBanner(kind: .info, text: l10n.t("spotlight-stale")).padding(.horizontal, Tokens.Space.s4)
                    }
                    if let parts = model.answer?.parts, !parts.isEmpty, model.failure == nil {
                        SpotlightParts(parts: parts) { model.query = $0 }
                    }
                    content
                }
                // A tap on empty space closes (FR-002); rows keep their own taps.
                .frame(maxWidth: .infinity, minHeight: area.size.height, alignment: .top)
                .contentShape(Rectangle())
                .onTapGesture { dismiss() }
                .background(GeometryReader { inner in
                    Color.clear.onChange(of: inner.frame(in: .named("spotlight")).minY >= -1, initial: true) { _, top in atTop = top }
                })
            }
            .coordinateSpace(name: "spotlight")
            .scrollDismissesKeyboard(.immediately)
            // With the keyboard already away, a pull down at the top closes; the drag that hides it does not.
            .simultaneousGesture(
                DragGesture(minimumDistance: 20)
                    .onChanged { _ in
                        if mayPullClosed == nil {
                            mayPullClosed = atTop && keyboardGone.map { Date().timeIntervalSince($0) > 0.5 } == true
                        }
                    }
                    .onEnded { drag in
                        if mayPullClosed == true, drag.translation.height > 90 { dismiss() }
                        mayPullClosed = nil
                    }
            )
            }
            // Under the results, so it sits above the keyboard; outside the scroll view, so no row rebuild takes
            // the keyboard again (FR-002, FR-003).
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                if let choice = model.choice {
                    MbButton("\(choice) ×", variant: .secondary, action: model.stepBack)
                }
                HStack(spacing: Tokens.Space.s2) {
                    MbSearchField(
                        label: l10n.t("spotlight-placeholder"), query: $model.query, loading: model.loading,
                        clearLabel: l10n.t("spotlight-clear"), showsLabel: false, autofocus: true,
                        onFocus: { keyboardGone = $0 ? nil : Date() }
                    )
                    MbIconButton(icon: "x", label: l10n.t("spotlight-close")) {
                        dismiss()
                    }
                }
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        .onAppear { if let resume, compose(resume) { resumed() } }
        .onChange(of: model.query) {
            model.all = false
            model.stale = false
        }
        .task(id: [AnyHashable(model.step), AnyHashable(model.attempt)]) {
            if let pause = SpotlightRules.pause(model.step.q) { try? await Task.sleep(for: pause) }
            guard !Task.isCancelled else { return }
            await model.run {
                if let failure = $0 as? StudentFailure { return failure.message(l10n) }
                if let error = $0 as? APIError { return AbsenceWords.message(error, l10n) }
                return l10n.t("spotlight-failed")
            }
        }
        .mbBottomSheet(
            isPresented: Binding(get: { composing != nil }, set: { if !$0 { composing = nil } }), title: l10n.t("behaviour-compose-title")
        ) {
            if let composing {
                ComposeSheet(model: composing) { _ in
                    self.composing = nil
                    dismiss()
                    // Said over the page the person comes back to (FR-047); a search note is sent at once, never queued.
                    inviter?.toast.show(l10n.t("behaviour-compose-sent"))
                }
            }
        }
    }

    @ViewBuilder private var content: some View {
        if let failure = model.failure {
            MbBanner(kind: .error, text: failure, actionLabel: l10n.t("spotlight-retry"), onAction: model.retry)
                .padding(.horizontal, Tokens.Space.s4)
        } else if let answer = model.answer {
            // A value with a problem withholds the rows (FR-009): the parts above say what to fix, not "no results".
            if answer.rows.isEmpty, answer.parts.contains(where: { $0.problem != nil }) {
                EmptyView()
            } else if answer.rows.isEmpty {
                MbEmptyState(text: l10n.t("spotlight-none"), icon: "search")
                    .frame(maxWidth: .infinity, minHeight: 240)
                if let suggestion = answer.suggestion {
                    MbListRow(primary: "\(l10n.t("spotlight-did-you-mean")) \(suggestion)", onTap: { model.query = suggestion })
                }
            } else {
                rows(answer)
            }
        } else {
            MbSkeleton(rows: 4).padding(Tokens.Space.s4)
        }
    }

    @ViewBuilder private func rows(_ answer: SpotlightAnswer) -> some View {
        let first = model.step.task == nil && model.step.record == nil
        let idle = first && model.step.q.isEmpty
        let best = first && answer.rows.first?.best == true ? answer.rows.first : nil
        let quick = SpotlightRules.quick(best, in: answer.rows)
        let tiles = idle ? Array(answer.rows.prefix(4)) : []
        let listed = answer.rows.dropFirst(tiles.count).filter { row in !quick.contains { $0.id == row.id } && row.id != best?.id }
        if idle { MbSectionHeader(text: l10n.t("spotlight-suggested")) }
        if !tiles.isEmpty {
            LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: Tokens.Space.s2) {
                ForEach(tiles) { row in tile(row) }
            }
            .padding(.horizontal, Tokens.Space.s4)
        }
        if let best {
            MbSectionHeader(text: l10n.t("spotlight-best"))
            line(best, browse: quick.isEmpty, divider: quick.isEmpty)
            if !quick.isEmpty {
                MbChipFlowLayout(spacing: Tokens.Space.s2, lineSpacing: Tokens.Space.s2) {
                    ForEach(quick) { row in
                        MbButton(row.title, variant: .secondary, icon: row.icon) { choose(row) }
                    }
                    if let record = best.record {
                        MbButton(l10n.t("nav-more"), variant: .quiet) { browse(record, best) }
                    }
                }
                .padding(.horizontal, Tokens.Space.s4)
                // The divider closes the best hit and its actions together, not the name alone.
                MbHairline(inset: Tokens.Space.s4).padding(.top, Tokens.Space.s3)
            }
            if !listed.isEmpty { MbSectionHeader(text: l10n.t("spotlight-more")) }
        }
        ForEach(listed) { row in line(row) }
        if !model.all, answer.total > answer.rows.count {
            MbListRow(primary: l10n.t("spotlight-all"), onTap: { model.all = true }, trailing: { MbChevron() })
        }
    }

    /// The row's detail, then the role it belongs to when it is not the active one (FR-023).
    private func detail(_ row: SpotlightRow) -> String? {
        let parts = [row.subtitle, row.roleLabel].compactMap { $0 }
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }

    @ViewBuilder private func line(_ row: SpotlightRow, browse showsBrowse: Bool = true, divider: Bool = true) -> some View {
        if let record = row.record, showsBrowse {
            MbListRow(
                primary: row.title, secondary: detail(row), showDivider: divider, trailingIsAction: true, onTap: { choose(row) },
                leading: { MbIconTile(icon: row.icon) },
                trailing: {
                    MbIconButton(icon: "chevron-right", label: "\(l10n.t("spotlight-browse")): \(row.title)") {
                        browse(record, row)
                    }
                }
            )
        } else {
            MbListRow(primary: row.title, secondary: detail(row), showDivider: divider, onTap: { choose(row) }, leading: { MbIconTile(icon: row.icon) })
        }
    }

    private func tile(_ row: SpotlightRow) -> some View {
        Button { choose(row) } label: {
            HStack(spacing: Tokens.Space.s3) {
                MbIconTile(icon: row.icon)
                VStack(alignment: .leading, spacing: 2) {
                    Text(verbatim: row.title).mbText(theme.type.body).foregroundStyle(theme.colors.fg).lineLimit(2)
                    if let detail = detail(row) {
                        Text(verbatim: detail).mbText(theme.type.caption).foregroundStyle(theme.colors.fg2).lineLimit(2)
                    }
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
            .padding(Tokens.Space.s3)
            .background(theme.colors.raised, in: RoundedRectangle(cornerRadius: theme.radius.control))
            .overlay(RoundedRectangle(cornerRadius: theme.radius.control).stroke(theme.colors.line, lineWidth: Tokens.Size.hair))
        }
        .buttonStyle(.plain)
    }

    private func browse(_ record: String, _ row: SpotlightRow) {
        model.browse(record, label: row.title, acting: row.membershipId)
    }

    private func choose(_ row: SpotlightRow) {
        if row.needs != nil, let task = row.task {
            model.choose(task: task, label: row.title, acting: row.membershipId)
            return
        }
        guard let target = row.target, model.mayOpen() else { return }
        if let membershipId = row.membershipId {
            openAs(SpotlightHandoff(membershipId: membershipId, target: target))
            return
        }
        if compose(target) { return }
        if target.screen.hasPrefix("write_"), let writer, let id = target.id {
            let audience: ConvRecipient.AsPayload = target.screen == "write_guardian" ? .guardian : .staff
            Task { await writer.open(recordId: id, audience) }
            return
        }
        if let route = spotlightRoute(target, role: role), allows(route.page) { open(route) }
    }

    @discardableResult private func compose(_ target: SpotlightTarget) -> Bool {
        guard target.screen == "behaviour_compose", let notes, let id = target.id else { return false }
        composing = BehaviourComposeModel.live(notes, studentIds: [id], groupId: nil)
        return true
    }
}

/// The values read from the typed words (FR-009), each removable, with its problem and its choices. Editing puts the
/// server's replacement query in the field; nothing is parsed here.
private struct SpotlightParts: View {
    let parts: [SpotlightPart]
    let apply: (String) -> Void

    @Environment(\.l10n) private var l10n

    var body: some View {
        MbSectionHeader(text: l10n.t("spotlight-parts"))
        ForEach(Array(parts.enumerated()), id: \.offset) { _, part in
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                MbChipFlowLayout(spacing: Tokens.Space.s2, lineSpacing: Tokens.Space.s2) {
                    MbStatusChip(kind: .neutral, label: part.label, showsIcon: false)
                        .accessibilityLabel("\(l10n.t("spotlight-part-kind-\(part.kind)")): \(part.label)")
                        .accessibilityValue(part.problem == nil ? "" : l10n.t("spotlight-chip-problem"))
                    MbIconButton(icon: "x", label: l10n.t("spotlight-chip-remove", part.label)) { apply(part.without) }
                }
                if let problem = part.problem { MbFieldMessage(text: problem, isError: true) }
                if !part.choices.isEmpty {
                    MbChipFlowLayout(spacing: Tokens.Space.s2, lineSpacing: Tokens.Space.s2) {
                        ForEach(Array(part.choices.enumerated()), id: \.offset) { _, choice in
                            MbButton(choice.label, variant: .secondary) { apply(choice.q) }
                        }
                    }
                    .accessibilityElement(children: .contain)
                    .accessibilityLabel(l10n.t("spotlight-chip-choose"))
                }
            }
            .padding(.horizontal, Tokens.Space.s4)
            .padding(.bottom, Tokens.Space.s2)
        }
    }
}
