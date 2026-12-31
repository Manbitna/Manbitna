import SwiftUI

/// Exercises, end-of-term and availability photo review (060 Slice 3 — p_read_ex, p_read_term, p_read_av).
/// Only crossed circles prefill answers; handwritten boxes are displayed as crops beside empty fields (FR-008).
/// Parity counterpart to Android `ExtrasPhotoReviewScreen.kt`.
struct ExtrasPhotoReviewView: View {
    let calls: PaperCalls
    let extras: PaperExtrasEntry
    let reading: SheetReading
    let onUpdateReading: (SheetReading) -> Void
    let onSaved: () -> Void
    let onBack: () -> Void

    @State private var work = PaperWork()
    @State private var handedIn: [String: Set<String>]
    @State private var newTitle = ""
    @State private var newSubject = ""
    @State private var newDue = ""
    @State private var termRows: [String: PaperTermRowInput]
    @State private var backNoteStudents: Set<String>
    @State private var availSlots: Set<String>
    @State private var at = 0
    @State private var keepOpen = false
    @State private var batch = UUID().uuidString.lowercased()

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    private var kind: String { extras.sheet.kind ?? "" }
    private var exIds: [String] { (extras.exercises ?? []).map(\.id) }
    private var unresolved: [(Int, AnswerReading)] { ReadingRules.unresolvedMemoAnswers(reading) }
    private var canSave: Bool { unresolved.isEmpty && extras.sheet.state != "entered" }

    init(
        calls: PaperCalls,
        extras: PaperExtrasEntry,
        reading: SheetReading,
        onUpdateReading: @escaping (SheetReading) -> Void,
        onSaved: @escaping () -> Void,
        onBack: @escaping () -> Void
    ) {
        self.calls = calls
        self.extras = extras
        self.reading = reading
        self.onUpdateReading = onUpdateReading
        self.onSaved = onSaved
        self.onBack = onBack

        let ids = (extras.exercises ?? []).map(\.id)
        _handedIn = State(initialValue: ReadingRules.buildExercisesPrefill(reading: reading, exerciseIds: ids))
        let (choices, backNotes) = ReadingRules.buildTermPrefill(reading: reading)
        var initialTerm: [String: PaperTermRowInput] = [:]
        for p in extras.students ?? [] {
            // Handwritten feedback, home activity, and goal fields always start empty (FR-008).
            initialTerm[p.id] = PaperTermRowInput(choices: choices[p.id] ?? [])
        }
        _termRows = State(initialValue: initialTerm)
        _backNoteStudents = State(initialValue: backNotes)
        let slots = ReadingRules.buildAvailabilityPrefill(reading: reading).map { "\($0.weekday):\($0.hour)" }
        _availSlots = State(initialValue: Set(slots))
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let problem = work.problem { MbBanner(kind: .error, text: problem) }
                Text(verbatim: "\(sheetName(extras.sheet.number, l10n, digits)) · \(extras.sheet.teacher)")
                    .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                if !unresolved.isEmpty { unresolvedCard }
                content
                MbCheckbox(label: l10n.t("paper-keep-open"), isOn: $keepOpen)
            }
            .padding(Tokens.Space.s3)
        }
        .background(theme.colors.bg)
        .safeAreaInset(edge: .bottom) {
            PaperFoot {
                let label = unresolved.isEmpty
                    ? l10n.t("paper-save")
                    : digits.format(l10n.t("paper-photo-remaining-pupils", unresolved.count))
                MbButton(label, icon: canSave ? "check" : nil, size: .wide, loading: work.busy, enabled: canSave) {
                    work.run(l10n.t("paper-error-register")) {
                        switch kind {
                        case "exercises":
                            let newEx = (!newTitle.isEmpty && !newSubject.isEmpty && !newDue.isEmpty)
                                ? [PaperNewExercise(title: newTitle, subject: newSubject, due: newDue)] : []
                            try await calls.saveExercises(extras.sheet.id, batch: batch, keepOpen: keepOpen, handedIn: handedIn, newExercises: newEx, fromPhoto: true)
                        case "term":
                            try await calls.saveTerm(extras.sheet.id, batch: batch, keepOpen: keepOpen, rows: termRows, fromPhoto: true)
                        case "availability":
                            try await calls.saveAvailability(extras.sheet.id, batch: batch, keepOpen: keepOpen, windows: slotsToWindows(availSlots), fromPhoto: true)
                        default: break
                        }
                        onSaved()
                    }
                }
            }
        }
        .navigationTitle(extras.sheet.name)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .topBarLeading) {
                Button(action: onBack) { Label(l10n.t("action-back"), systemImage: "chevron.backward") }
            }
        }
    }

    private func resolveAnswer(_ pageNo: Int, _ ans: AnswerReading, _ value: String) {
        let next = ReadingRules.settleMemoAnswer(reading, pageNumber: pageNo, row: ans.row, field: ans.field, value: value)
        onUpdateReading(next)
        if value == "1" {
            switch kind {
            case "exercises":
                if ans.field.hasPrefix("ex_"), let sid = ans.studentId, let idx = Int(ans.field.dropFirst(3)), idx < exIds.count {
                    var set = handedIn[sid] ?? []
                    set.insert(exIds[idx])
                    handedIn[sid] = set
                }
            case "term":
                if ans.field.hasPrefix("ch_"), let sid = ans.studentId, let idx = Int(ans.field.dropFirst(3)) {
                    var cur = termRows[sid] ?? PaperTermRowInput()
                    cur.choices.insert(idx)
                    termRows[sid] = cur
                }
            case "availability":
                let days = [7, 1, 2, 3, 4, 5, 6]
                if ans.field.hasPrefix("h_"), let hour = Int(ans.field.dropFirst(2)), ans.row < days.count {
                    availSlots.insert("\(days[ans.row]):\(hour)")
                }
            default: break
            }
        }
    }

    private var unresolvedCard: some View {
        MbListCard {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                Text(verbatim: digits.format(l10n.t("paper-photo-to-confirm-count", unresolved.count)))
                    .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                ForEach(Array(unresolved.enumerated()), id: \.offset) { _, pair in
                    unresolvedRow(pageNo: pair.0, ans: pair.1)
                }
            }
            .padding(Tokens.Space.s3)
        }
    }

    private func unresolvedRow(pageNo: Int, ans: AnswerReading) -> some View {
        let who = (extras.students ?? []).first { $0.id == ans.studentId }?.name
            ?? (extras.days ?? []).dropFirst(ans.row).first?.label
            ?? digits.format(String(ans.row + 1))
        return VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            Text(verbatim: "\(who) · \(ans.field)").mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
            HStack(spacing: Tokens.Space.s1) {
                ForEach(Array(ans.circleCrops.enumerated()), id: \.offset) { _, crop in
                    if let cg = crop.makeCGImage() {
                        Image(decorative: cg, scale: 1).resizable().scaledToFit().frame(maxHeight: 40).clipShape(RoundedRectangle(cornerRadius: 4))
                    }
                }
            }
            HStack(spacing: Tokens.Space.s2) {
                MbButton(l10n.t("paper-photo-confirm-choice", "✓"), variant: .secondary, size: .wide) { resolveAnswer(pageNo, ans, "1") }
                MbButton(l10n.t("action-cancel"), variant: .secondary, size: .wide) { resolveAnswer(pageNo, ans, "") }
            }
        }
    }

    @ViewBuilder private var content: some View {
        switch kind {
        case "exercises":
            let exs = extras.exercises ?? []
            ForEach(extras.students ?? []) { pupil in
                let already = Set(pupil.row?.handed_in ?? [])
                MbListCard {
                    VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                        Text(verbatim: pupil.name).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                        ForEach(exs) { ex in
                            let done = already.contains(ex.id)
                            MbCheckbox(label: "\(ex.title) · \(ex.due)", isOn: Binding(
                                get: { done || (handedIn[pupil.id]?.contains(ex.id) ?? false) },
                                set: { on in
                                    guard !done else { return }
                                    var set = handedIn[pupil.id] ?? []
                                    if on { set.insert(ex.id) } else { set.remove(ex.id) }
                                    handedIn[pupil.id] = set
                                }
                            ))
                        }
                    }
                    .padding(Tokens.Space.s3)
                }
            }
            let boxCrop = reading.pages.values.compactMap { $0.handwritingCrops["sheet:new_exercises"] }.first
            MbListCard {
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    Text(verbatim: l10n.t("paper-exercises-new")).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    if let cg = boxCrop?.makeCGImage() {
                        Image(decorative: cg, scale: 1).resizable().scaledToFit().frame(maxHeight: 120).clipShape(RoundedRectangle(cornerRadius: 4))
                    }
                    MbTextField(label: l10n.t("paper-exercises-title"), text: $newTitle)
                    MbTextField(label: l10n.t("paper-exercises-subject"), text: $newSubject)
                    MbTextField(label: l10n.t("paper-exercises-due"), text: $newDue)
                }
                .padding(Tokens.Space.s3)
            }
        case "term":
            let pupils = extras.students ?? []
            if !pupils.isEmpty {
                let index = min(max(at, 0), pupils.count - 1)
                let pupil = pupils[index]
                let row = termRows[pupil.id] ?? PaperTermRowInput()
                let labels = extras.labels ?? []
                let pWell = extras.group_prefixes?.first ?? l10n.t("paper-term-group-well")
                let pImprove = (extras.group_prefixes?.count ?? 0) > 1 ? extras.group_prefixes![1] : l10n.t("paper-term-group-improve")
                let pHome = (extras.group_prefixes?.count ?? 0) > 2 ? extras.group_prefixes![2] : l10n.t("paper-term-group-home")
                Text(verbatim: l10n.t("paper-pupil-of", digits.format("\(index + 1)"), digits.format("\(pupils.count)")))
                    .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                if backNoteStudents.contains(pupil.id) {
                    MbBanner(kind: .info, text: l10n.t("paper-term-back-note"))
                }
                let pageNo = index / 6 + 1
                let pageRow = index % 6
                let goalNewCrop = reading.pages[pageNo]?.handwritingCrops["\(pageRow):goal_new"]
                let goalRevCrop = reading.pages[pageNo]?.handwritingCrops["\(pageRow):goal_review"]
                MbListCard {
                    VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                        Text(verbatim: pupil.name).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                        ForEach([(pWell, 0..<3), (pImprove, 3..<6), (pHome, 6..<9)], id: \.0) { heading, range in
                            Text(verbatim: heading).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg2)
                            ForEach(Array(range), id: \.self) { i in
                                if i < labels.count {
                                    MbCheckbox(label: labels[i], isOn: Binding(
                                        get: { row.choices.contains(i) },
                                        set: { on in
                                            var updated = row
                                            if on { updated.choices.insert(i) } else { updated.choices.remove(i) }
                                            termRows[pupil.id] = updated
                                        }
                                    ))
                                }
                            }
                        }
                        MbTextField(label: l10n.t("paper-term-feedback"), text: Binding(
                            get: { row.feedback }, set: { var u = row; u.feedback = $0; termRows[pupil.id] = u }
                        ))
                        MbTextField(label: l10n.t("paper-term-home-activity"), text: Binding(
                            get: { row.homeActivity }, set: { var u = row; u.homeActivity = $0; termRows[pupil.id] = u }
                        ))
                        if let cg = goalNewCrop?.makeCGImage() {
                            Image(decorative: cg, scale: 1).resizable().scaledToFit().frame(maxHeight: 80).clipShape(RoundedRectangle(cornerRadius: 4))
                        }
                        MbTextField(label: l10n.t("paper-term-goal-new"), text: Binding(
                            get: { row.goalNew }, set: { var u = row; u.goalNew = $0; termRows[pupil.id] = u }
                        ))
                        if let cg = goalRevCrop?.makeCGImage() {
                            Image(decorative: cg, scale: 1).resizable().scaledToFit().frame(maxHeight: 80).clipShape(RoundedRectangle(cornerRadius: 4))
                        }
                        MbTextField(label: l10n.t("paper-term-goal-review"), text: Binding(
                            get: { row.goalReview }, set: { var u = row; u.goalReview = $0; termRows[pupil.id] = u }
                        ))
                        if let preview = composeTermNote(labels: labels, prefixWell: pWell, prefixImprove: pImprove, chosen: row.choices, feedbackTyped: row.feedback, homeTyped: row.homeActivity) {
                            let combined = [preview.feedback, preview.home].filter { !$0.isEmpty }.joined(separator: " / ")
                            if !combined.isEmpty {
                                let previewLine = "\(l10n.t("paper-term-preview")): \(combined)"
                                Text(verbatim: previewLine)
                                    .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                            }
                        } else {
                            MbBanner(kind: .error, text: l10n.t("paper-error-note-long"))
                        }
                    }
                    .padding(Tokens.Space.s3)
                }
                HStack(spacing: Tokens.Space.s2) {
                    MbButton(l10n.t("paper-previous-pupil"), variant: .secondary, size: .wide, enabled: index > 0) { at = index - 1 }
                    MbButton(l10n.t("paper-next-pupil"), variant: .secondary, size: .wide, enabled: index < pupils.count - 1) { at = index + 1 }
                }
            }
        case "availability":
            let hours = extras.hours ?? []
            ForEach(extras.days ?? []) { day in
                MbListCard {
                    VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                        Text(verbatim: day.label).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                        ForEach(hours) { h in
                            let key = "\(day.weekday):\(h.hour)"
                            MbCheckbox(label: h.label, isOn: Binding(
                                get: { availSlots.contains(key) },
                                set: { on in if on { availSlots.insert(key) } else { availSlots.remove(key) } }
                            ))
                        }
                    }
                    .padding(Tokens.Space.s3)
                }
            }
        default:
            EmptyView()
        }
    }
}
