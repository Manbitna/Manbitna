import SwiftUI

/// The screen a Spotlight target opens, or nil when this app has none.
func spotlightRoute(_ target: SpotlightTarget, role: String) -> SchoolRoute? {
    let id = target.id
    let query = target.query
    let date = query["date"]
    func with(_ page: SchoolPage) -> SchoolRoute? { id.map { SchoolRoute(page, id: $0) } }
    func keeping(_ keys: String...) -> [String: String] { query.filter { keys.contains($0.key) } }
    switch target.screen {
    case "page": return spotlightPage(target.page, role: role).map { SchoolRoute($0) }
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
    case "enrol_student": return SchoolRoute(.Enrol)
    case "presence_compose": return with(.PresenceCompose)
    case "presence_group": return with(.PresenceGroup)
    case "extra_session_form": return SchoolRoute(.ExtraSessionForm, relatedId: id)
    default: return nil
    }
}

/// The app page behind a navigation id of the server (`nav.rs`).
private func spotlightPage(_ id: String?, role: String) -> SchoolPage? {
    switch id {
    case "inbox": .Inbox
    case "profile": .OwnStudentProfile
    case "today", "sessions": .Today
    case "my-week": role == "teacher" ? .Registers : .FamilyWeek
    case "timetable", "group-week": .Timetables
    case "groups", "my-groups": .Groups
    case "notification-center": .NotificationCenter
    case "conversations": .Conversations
    case "suggestions": .Suggestions
    case "behaviour-notes": .BehaviourNotes
    case "my-behaviour-notes": .MyBehaviourNotes
    case "calendar": .Calendar
    case "late-registers": .Outstanding
    case "children-timetable": .FamilyWeek
    case "students": .Students
    case "staff": .Staff
    case "my-record": .OwnStaff
    case "people": .PeopleAdmin
    case "employees": .Employees
    case "inventory": .Inventory
    case "tuition": .Tuition
    case "pay": .Statement
    case "settings": .Settings
    default: nil
    }
}

/// Spotlight (044): one field over records, tasks and pages. A row only opens a page or a form, it never
/// saves or sends (FR-014).
struct SpotlightView: View {
    @State var model: SpotlightModel
    let role: String
    let allows: (SchoolPage) -> Bool
    let open: (SchoolRoute) -> Void
    let notes: BehaviourService?

    @State private var composing: BehaviourComposeModel?
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(spacing: 0) {
            // Outside the scroll view: a lazy row is rebuilt on scroll and would take the keyboard again (FR-003).
            MbSearchField(
                label: l10n.t("spotlight-placeholder"), query: $model.query, loading: model.loading,
                clearLabel: l10n.t("spotlight-clear"), showsLabel: false, autofocus: true
            )
            .padding(Tokens.Space.s4)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    if model.canStepBack {
                        MbListRow(primary: l10n.t("spotlight-back"), onTap: model.stepBack)
                    }
                    if model.stale {
                        MbBanner(kind: .info, text: l10n.t("spotlight-stale")).padding(.horizontal, Tokens.Space.s4)
                    }
                    if let parts = model.answer?.parts, !parts.isEmpty, model.failure == nil {
                        SpotlightParts(parts: parts) { model.query = $0 }
                    }
                    content
                }
            }
            .scrollDismissesKeyboard(.immediately)
        }
        .background(theme.colors.bg)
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
                ComposeSheet(model: composing) { _ in self.composing = nil }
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
        ForEach(Array(answer.rows.enumerated()), id: \.element.id) { index, row in
            if index == 0, model.step.task == nil, model.step.record == nil {
                if model.step.q.isEmpty {
                    MbSectionHeader(text: l10n.t("spotlight-suggested"))
                } else if row.best {
                    MbSectionHeader(text: l10n.t("spotlight-best"))
                }
            }
            if index == 1, answer.rows.first?.best == true { MbSectionHeader(text: l10n.t("spotlight-more")) }
            if let record = row.record {
                MbListRow(
                    primary: row.title, secondary: row.subtitle, trailingIsAction: true, onTap: { choose(row) },
                    leading: { MbIconTile(icon: row.icon) },
                    trailing: {
                        MbIconButton(icon: "chevron-right", label: "\(l10n.t("spotlight-browse")): \(row.title)") {
                            model.browse(record)
                        }
                    }
                )
            } else {
                MbListRow(primary: row.title, secondary: row.subtitle, onTap: { choose(row) }, leading: { MbIconTile(icon: row.icon) })
            }
        }
        if !model.all, answer.total > answer.rows.count {
            MbListRow(primary: l10n.t("spotlight-all"), onTap: { model.all = true }, trailing: { MbChevron() })
        }
    }

    private func choose(_ row: SpotlightRow) {
        if row.needs != nil, let task = row.task {
            model.choose(task: task)
            return
        }
        guard let target = row.target, model.mayOpen() else { return }
        if target.screen == "behaviour_compose", let notes, let id = target.id {
            composing = BehaviourComposeModel.live(notes, studentIds: [id], groupId: nil)
            return
        }
        if let route = spotlightRoute(target, role: role), allows(route.page) { open(route) }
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
