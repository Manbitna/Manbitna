import SwiftUI

/// Recitation and start sheet photo review (060 Slice 2 — US3 part 1, p_read_rec, p_read_start).
/// Only crossed circles prefill answers; handwritten cells are displayed as crops beside empty fields (FR-008).
/// Parity counterpart to Android `MemoPhotoReviewScreen.kt`.
struct MemoPhotoReviewView: View {
    let calls: PaperCalls
    let memo: PaperMemoSheet
    let reading: SheetReading
    let onUpdateReading: (SheetReading) -> Void
    let onSaved: () -> Void
    let onBack: () -> Void

    @State private var work = PaperWork()
    @State private var rows: [String: PaperMemoRow]
    @State private var keepOpen = false
    @State private var at = 0
    @State private var expandedClear: Set<String> = []
    @State private var batch = UUID().uuidString.lowercased()

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    private var isStart: Bool { memo.sheet.kind == "start" }
    private var owedMap: [String: Int] {
        Dictionary(uniqueKeysWithValues: memo.students.compactMap { p in p.suggested?.owed.map { (p.id, $0) } })
    }
    private var pupilIndexById: [String: Int] {
        Dictionary(uniqueKeysWithValues: memo.students.enumerated().map { ($0.element.id, $0.offset) })
    }
    private var unresolved: [(Int, AnswerReading)] { ReadingRules.unresolvedMemoAnswers(reading) }
    private var canSave: Bool { unresolved.isEmpty && memo.note == nil && memo.sheet.state != "entered" }

    init(
        calls: PaperCalls,
        memo: PaperMemoSheet,
        reading: SheetReading,
        onUpdateReading: @escaping (SheetReading) -> Void,
        onSaved: @escaping () -> Void,
        onBack: @escaping () -> Void
    ) {
        self.calls = calls
        self.memo = memo
        self.reading = reading
        self.onUpdateReading = onUpdateReading
        self.onSaved = onSaved
        self.onBack = onBack

        let isStart = memo.sheet.kind == "start"
        let owed = Dictionary(uniqueKeysWithValues: memo.students.compactMap { p in p.suggested?.owed.map { (p.id, $0) } })
        let prefill = ReadingRules.buildMemoPrefill(reading: reading, owedByStudentId: owed, isStart: isStart)
        var initial: [String: PaperMemoRow] = [:]
        for p in memo.students {
            let f = prefill[p.id] ?? [:]
            if isStart {
                // Handwritten size/surah/verse stay empty (FR-008).
                initial[p.id] = PaperMemoRow(unit: f["unit"] ?? p.row?.unit?.unit ?? "")
            } else {
                initial[p.id] = PaperMemoRow(
                    done: f["done"] ?? "",
                    new: f["new"] ?? "",
                    review: f["review"] ?? "",
                    repeats: f["repeat"] ?? ""
                )
            }
        }
        _rows = State(initialValue: initial)
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let problem = work.problem { MbBanner(kind: .error, text: problem) }
                HStack(spacing: Tokens.Space.s1) {
                    MbIconImage(name: "file-text", size: 16, color: theme.colors.fg2)
                    Text(verbatim: "\(sheetName(memo.sheet.number, l10n, digits)) · \(memo.sheet.teacher)")
                        .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                }
                if let note = memo.note { MbBanner(kind: .info, text: note) }
                if !unresolved.isEmpty { unresolvedCard }
                if isStart { startSection } else { recitationSection }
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
                        try await calls.saveMemo(memo.sheet.id, batch: batch, keepOpen: keepOpen, start: isStart, rows: rows, fromPhoto: true)
                        onSaved()
                    }
                }
            }
        }
        .navigationTitle(memo.sheet.name)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .topBarLeading) {
                Button(action: onBack) { Label(l10n.t("action-back"), systemImage: "chevron.backward") }
            }
        }
    }

    private var unresolvedCard: some View {
        MbListCard {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                HStack(spacing: Tokens.Space.s2) {
                    MbIconImage(name: "circle-help", size: 20, color: theme.colors.late)
                    Text(verbatim: digits.format(l10n.t("paper-photo-to-confirm-count", unresolved.count)))
                        .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                }
                ForEach(Array(unresolved.enumerated()), id: \.offset) { _, pair in
                    let (pageNo, ans) = pair
                    let pupilName = memo.students.first { $0.id == ans.studentId }?.name ?? digits.format(String(ans.row + 1))
                    let opts = optionsFor(ans.field)
                    VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                        HStack {
                            Text(verbatim: "\(pupilName) · \(fieldLabel(ans.field))")
                                .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg).lineLimit(2)
                            Spacer()
                            Text(verbatim: reasonLabel(ans.doubtReason))
                                .mbText(theme.type.small).foregroundStyle(theme.colors.late)
                        }
                        HStack(spacing: Tokens.Space.s1) {
                            ForEach(Array(opts.prefix(4).enumerated()), id: \.offset) { idx, opt in
                                let selected = ans.confirmed && ans.settledValue == opt.value
                                let suggested = !ans.confirmed && ans.proposedValue == opt.value
                                let crop = ans.circleCrops.indices.contains(idx) ? ans.circleCrops[idx] : nil
                                Button { applyChoice(pageNumber: pageNo, answer: ans, value: opt.value) } label: {
                                    VStack(spacing: Tokens.Space.s1) {
                                        if let crop, let cg = crop.makeCGImage() {
                                            Image(decorative: cg, scale: 1.0).resizable().scaledToFill()
                                                .frame(width: 28, height: 28).clipShape(RoundedRectangle(cornerRadius: 6))
                                        }
                                        Text(verbatim: opt.label).mbText(theme.type.small)
                                            .foregroundStyle(selected ? theme.colors.onMain : theme.colors.fg).lineLimit(1)
                                    }
                                    .frame(maxWidth: .infinity, minHeight: 48)
                                    .padding(Tokens.Space.s1)
                                    .background(selected ? theme.colors.main : theme.colors.bg, in: RoundedRectangle(cornerRadius: theme.radius.control))
                                    .overlay(
                                        RoundedRectangle(cornerRadius: theme.radius.control)
                                            .stroke(selected || suggested ? theme.colors.main : theme.colors.line, lineWidth: suggested ? 2 : 1)
                                    )
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }
                }
            }
            .padding(Tokens.Space.s4)
        }
    }

    @ViewBuilder private var startSection: some View {
        if !memo.students.isEmpty {
            let index = min(at, memo.students.count - 1)
            let pupil = memo.students[index]
            let row = Binding(get: { rows[pupil.id] ?? PaperMemoRow() }, set: { rows[pupil.id] = $0 })
            Text(verbatim: l10n.t("paper-pupil-of", digits.format(String(index + 1)), digits.format(String(memo.students.count))))
                .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            MbListCard {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    Text(verbatim: pupil.name).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    select(l10n.t("progress-unit"), memo.units, row.unit)
                    cropBox(cropFor(pupil.id, "unit_size"), l10n.t("progress-unit-size"))
                    if row.wrappedValue.unit == "verses" || cropFor(pupil.id, "unit_size") != nil {
                        MbTextField(label: l10n.t("progress-unit-size"), text: row.size, kind: .number)
                    }
                    cropBox(cropFor(pupil.id, "start_surah"), l10n.t("progress-surah"))
                    select(l10n.t("progress-surah"), memo.surahs, row.surah)
                    cropBox(cropFor(pupil.id, "start_verse"), l10n.t("paper-col-verse"))
                    MbTextField(label: l10n.t("paper-col-verse"), text: row.verse, kind: .number)
                }
                .padding(Tokens.Space.s4)
            }
            HStack(spacing: Tokens.Space.s2) {
                MbButton(l10n.t("paper-previous-pupil"), variant: .secondary, size: .wide, enabled: index > 0) { at = index - 1 }
                MbButton(l10n.t("paper-next-pupil"), variant: .secondary, size: .wide, enabled: index < memo.students.count - 1) { at = index + 1 }
            }
        }
    }

    @ViewBuilder private var recitationSection: some View {
        let handwritten = memo.students.compactMap { p in cropFor(p.id, "other_passage").map { (p, $0) } }
        if !handwritten.isEmpty {
            MbListCard {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    HStack(spacing: Tokens.Space.s2) {
                        MbIconImage(name: "pencil", size: 20, color: theme.colors.mainText)
                        Text(verbatim: digits.format(l10n.t("paper-photo-handwriting-count", handwritten.count)))
                            .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    }
                    ForEach(handwritten, id: \.0.id) { pupil, crop in
                        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                            Text(verbatim: pupil.name).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                            cropBox(crop, l10n.t("paper-photo-handwriting-other"))
                        }
                    }
                }
                .padding(Tokens.Space.s4)
            }
        }
        MbListCard {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                HStack(spacing: Tokens.Space.s2) {
                    MbIconImage(name: "circle-check", size: 20, color: theme.colors.present)
                    Text(verbatim: digits.format(l10n.t("paper-photo-clear-count", memo.students.count)))
                        .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                }
                ForEach(memo.students) { pupil in
                    let expanded = expandedClear.contains(pupil.id)
                    let row = Binding(get: { rows[pupil.id] ?? PaperMemoRow() }, set: { rows[pupil.id] = $0 })
                    VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                        Button {
                            if expanded { expandedClear.remove(pupil.id) } else { expandedClear.insert(pupil.id) }
                        } label: {
                            HStack(spacing: Tokens.Space.s2) {
                                Text(verbatim: pupil.name).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                                Spacer()
                                let sum = summary(row.wrappedValue)
                                if !sum.isEmpty { MbStatusChip(kind: .present, label: sum) }
                                MbIconImage(name: expanded ? "chevron-up" : "chevron-down", size: 18, color: theme.colors.fg2)
                            }
                            .frame(minHeight: 44)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        if expanded && pupil.open {
                            if let owed = pupil.suggested?.owed {
                                MbTextField(label: l10n.t("paper-done-count"), text: row.done, kind: .number, help: digits.format("/ \(owed)"))
                            }
                            if let passage = pupil.suggested?.new { select("\(l10n.t("progress-kind-new")): \(passage)", memo.words, row.new) }
                            if let passage = pupil.suggested?.review { select("\(l10n.t("paper-col-review")): \(passage)", memo.words, row.review) }
                            MbTextField(label: l10n.t("paper-col-next"), text: row.repeats, kind: .number)
                        }
                    }
                }
            }
            .padding(Tokens.Space.s4)
        }
        MbCheckbox(label: l10n.t("paper-keep-open"), isOn: $keepOpen)
    }

    @ViewBuilder private func cropBox(_ crop: ImageCrop?, _ label: String) -> some View {
        if let crop, let cg = crop.makeCGImage() {
            VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                Text(verbatim: label).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                Image(decorative: cg, scale: 1.0)
                    .resizable().scaledToFit()
                    .frame(maxWidth: .infinity, minHeight: 44, maxHeight: 96)
                    .padding(Tokens.Space.s1)
                    .background(theme.colors.bg, in: RoundedRectangle(cornerRadius: theme.radius.control))
                    .overlay(RoundedRectangle(cornerRadius: theme.radius.control).stroke(theme.colors.line, lineWidth: 1))
            }
        }
    }

    private func select(_ label: String, _ choices: [PaperChoice]?, _ value: Binding<String>) -> some View {
        MbSelect(
            label: label,
            options: [MbOption(id: "", label: l10n.t("action-choose"))] + (choices ?? []).map { MbOption(id: $0.value, label: $0.label) },
            selectedId: value.wrappedValue
        ) { value.wrappedValue = $0 }
    }

    private func cropFor(_ pupilId: String, _ colKey: String) -> ImageCrop? {
        guard let globalIdx = pupilIndexById[pupilId] else { return nil }
        let pageSize = max(1, memo.page_size ?? 12)
        let pageNo = (globalIdx / pageSize) + 1
        let localRow = globalIdx % pageSize
        return reading.pages[pageNo]?.handwritingCrops["\(localRow):\(colKey)"]
    }

    private func optionsFor(_ field: String) -> [PaperChoice] {
        switch field {
        case "owed": [PaperChoice(value: "all", label: l10n.t("paper-col-all")), PaperChoice(value: "half", label: l10n.t("paper-col-half"))]
        case "new_grade", "review_grade": memo.words ?? []
        case "next_repeat": ["5", "10", "20"].map { PaperChoice(value: $0, label: digits.format($0)) }
        case "unit": memo.units ?? []
        default: []
        }
    }

    private func applyChoice(pageNumber: Int, answer: AnswerReading, value: String) {
        onUpdateReading(ReadingRules.settleMemoAnswer(reading, pageNumber: pageNumber, row: answer.row, field: answer.field, value: value))
        guard let studentId = answer.studentId else { return }
        var row = rows[studentId] ?? PaperMemoRow()
        switch answer.field {
        case "owed":
            if let asked = owedMap[studentId] { row.done = String(value == "all" ? asked : asked / 2) }
        case "new_grade": row.new = value
        case "review_grade": row.review = value
        case "next_repeat": row.repeats = value
        case "unit": row.unit = value
        default: break
        }
        rows[studentId] = row
    }

    private func fieldLabel(_ field: String) -> String {
        switch field {
        case "owed": l10n.t("paper-col-owed")
        case "new_grade": l10n.t("progress-kind-new")
        case "review_grade": l10n.t("paper-col-review")
        case "next_repeat": l10n.t("paper-col-next")
        case "unit": l10n.t("progress-unit")
        default: l10n.t("paper-sheet")
        }
    }

    private func reasonLabel(_ reason: DoubtReason?) -> String {
        switch reason {
        case .multiple: l10n.t("paper-photo-reason-double")
        case .multipleUnderlined: l10n.t("paper-photo-reason-double-underlined")
        case .faint: l10n.t("paper-photo-reason-faint")
        case .unread, nil: l10n.t("paper-photo-reason-unread")
        }
    }

    private func summary(_ row: PaperMemoRow) -> String {
        let words = Dictionary(uniqueKeysWithValues: (memo.words ?? []).map { ($0.value, $0.label) })
        return [
            row.new.isEmpty ? nil : (words[row.new] ?? row.new),
            row.review.isEmpty ? nil : (words[row.review] ?? row.review),
            row.repeats.isEmpty ? nil : digits.format(row.repeats),
        ].compactMap { $0 }.joined(separator: " · ")
    }
}
