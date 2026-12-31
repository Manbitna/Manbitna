import SwiftUI

/// Exercises, end-of-term and availability sheets + choices settings (061 US5). Android: `paper/PaperExtrasScreen.kt`.

struct PaperExercise: Decodable, Sendable, Identifiable {
    let id: String
    let title: String
    let subject: String?
    let due: String
}

struct PaperAvailWindow: Codable, Sendable, Equatable {
    let weekday: Int
    let start: String
    let end: String
}

struct PaperAvailDay: Decodable, Sendable, Identifiable {
    let weekday: Int
    let label: String
    var id: Int { weekday }
}

struct PaperAvailHour: Decodable, Sendable, Identifiable {
    let hour: Int
    let label: String
    var id: Int { hour }
}

struct PaperExtrasPupil: Decodable, Sendable, Identifiable {
    struct Row: Decodable, Sendable { let handed_in: [String]? }
    let id: String
    let name: String
    let row: Row?
}

struct PaperExtrasEntry: Decodable, Sendable {
    let sheet: PaperSheetRow
    let students: [PaperExtrasPupil]?
    let exercises: [PaperExercise]?
    let labels: [String]?
    let group_prefixes: [String]?
    let windows: [PaperAvailWindow]?
    let days: [PaperAvailDay]?
    let hours: [PaperAvailHour]?
}

struct PaperNewExercise: Sendable {
    var title: String
    var subject: String
    var due: String
}

struct PaperTermRowInput: Equatable, Sendable {
    var choices: Set<Int> = []
    var feedback = ""
    var homeActivity = ""
    var goalNew = ""
    var goalReview = ""
}

/// Mirrors Rust `domain::paper::compose_term_note` so preview matches saved text.
func composeTermNote(
    labels: [String],
    prefixWell: String,
    prefixImprove: String,
    chosen: Set<Int>,
    feedbackTyped: String,
    homeTyped: String
) -> (feedback: String, home: String)? {
    let indices = chosen.filter { $0 >= 0 && $0 < min(labels.count, 9) }.sorted()
    let well = indices.filter { $0 < 3 }.map { labels[$0] }
    let improve = indices.filter { $0 >= 3 && $0 < 6 }.map { labels[$0] }
    let home = indices.filter { $0 >= 6 }.map { labels[$0] }
    var fbParts: [String] = []
    if !well.isEmpty { fbParts.append("\(prefixWell): \(well.joined(separator: "، "))") }
    if !improve.isEmpty { fbParts.append("\(prefixImprove): \(improve.joined(separator: "، "))") }
    var feedback = fbParts.joined(separator: ". ")
    let ft = feedbackTyped.trimmingCharacters(in: .whitespacesAndNewlines)
    if !ft.isEmpty { feedback = feedback.isEmpty ? ft : "\(feedback). \(ft)" }
    var homeActivity = home.joined(separator: "، ")
    let ht = homeTyped.trimmingCharacters(in: .whitespacesAndNewlines)
    if !ht.isEmpty { homeActivity = homeActivity.isEmpty ? ht : "\(homeActivity). \(ht)" }
    guard feedback.count <= 280, homeActivity.count <= 280 else { return nil }
    return (feedback, homeActivity)
}

func slotsToWindows(_ selected: Set<String>) -> [PaperAvailWindow] {
    let days = [7, 1, 2, 3, 4, 5, 6]
    var out: [PaperAvailWindow] = []
    for day in days {
        let hours = selected.compactMap { key -> Int? in
            let parts = key.split(separator: ":")
            guard parts.count == 2, Int(parts[0]) == day else { return nil }
            return Int(parts[1])
        }.sorted()
        guard let first = hours.first else { continue }
        var start = first
        var end = first + 1
        for h in hours.dropFirst() {
            if h == end {
                end = h + 1
            } else {
                out.append(PaperAvailWindow(weekday: day, start: String(format: "%02d:00", start), end: String(format: "%02d:00", end)))
                start = h
                end = h + 1
            }
        }
        out.append(PaperAvailWindow(weekday: day, start: String(format: "%02d:00", start), end: String(format: "%02d:00", end)))
    }
    return out
}

extension PaperCalls {
    func extras(_ id: String) async throws -> PaperExtrasEntry {
        try JSONDecoder().decode(PaperExtrasEntry.self, from: await source.page("/paper/sheets/\(id)", query: []))
    }

    func saveExercises(
        _ id: String, batch: String, keepOpen: Bool,
        handedIn: [String: Set<String>], newExercises: [PaperNewExercise], fromPhoto: Bool = false
    ) async throws {
        let rows: [[String: Any]] = handedIn.compactMap { student, exIds in
            guard !exIds.isEmpty else { return nil }
            return ["student_id": student, "handed_in": Array(exIds)]
        }
        let created: [[String: Any]] = newExercises.compactMap { ex in
            guard !ex.title.trimmingCharacters(in: .whitespaces).isEmpty else { return nil }
            return ["title": ex.title.trimmingCharacters(in: .whitespaces), "subject": ex.subject.trimmingCharacters(in: .whitespaces), "due": ex.due.trimmingCharacters(in: .whitespaces)]
        }
        try await source.put("/paper/sheets/\(id)", json: body([
            "batch_id": batch, "keep_open": keepOpen, "from_photo": fromPhoto,
            "rows": rows, "new_exercises": created,
        ]))
    }

    func saveTerm(
        _ id: String, batch: String, keepOpen: Bool,
        rows: [String: PaperTermRowInput], fromPhoto: Bool = false
    ) async throws {
        let typed: [[String: Any]] = rows.compactMap { student, row in
            if row.choices.isEmpty && row.feedback.trimmingCharacters(in: .whitespaces).isEmpty && row.homeActivity.trimmingCharacters(in: .whitespaces).isEmpty && row.goalNew.trimmingCharacters(in: .whitespaces).isEmpty && row.goalReview.trimmingCharacters(in: .whitespaces).isEmpty {
                return nil
            }
            var o: [String: Any] = [
                "student_id": student,
                "choices": row.choices.sorted(),
                "feedback": row.feedback.trimmingCharacters(in: .whitespaces),
                "home_activity": row.homeActivity.trimmingCharacters(in: .whitespaces),
            ]
            if let gn = PaperMemoRow.number(row.goalNew) { o["goal_new"] = gn }
            if let gr = PaperMemoRow.number(row.goalReview) { o["goal_review"] = gr }
            return o
        }
        try await source.put("/paper/sheets/\(id)", json: body([
            "batch_id": batch, "keep_open": keepOpen, "from_photo": fromPhoto, "rows": typed,
        ]))
    }

    func saveAvailability(_ id: String, batch: String, keepOpen: Bool, windows: [PaperAvailWindow], fromPhoto: Bool = false) async throws {
        let arr = windows.map { ["weekday": $0.weekday, "start": $0.start, "end": $0.end] as [String: Any] }
        try await source.put("/paper/sheets/\(id)", json: body([
            "batch_id": batch, "keep_open": keepOpen, "from_photo": fromPhoto, "windows": arr,
        ]))
    }

    func choices() async throws -> [String] {
        struct Reply: Decodable { let labels: [String] }
        return try JSONDecoder().decode(Reply.self, from: await source.page("/paper/choices", query: [])).labels
    }

    func setChoices(_ labels: [String]) async throws {
        try await source.put("/paper/choices", json: body(["labels": labels]))
    }
}

struct PaperExtrasView: View {
    let calls: PaperCalls
    let sheetId: String

    @State private var work = PaperWork()
    @State private var entry: PaperExtrasEntry?
    @State private var at = 0
    @State private var keep = false
    @State private var saved = false
    @State private var batch = UUID().uuidString.lowercased()
    @State private var handedIn: [String: Set<String>] = [:]
    @State private var newTitle = ""
    @State private var newSubject = ""
    @State private var newDue = ""
    @State private var termRows: [String: PaperTermRowInput] = [:]
    @State private var availSlots: Set<String> = []
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    private var open: Bool { entry.map { !saved && $0.sheet.state != "entered" } ?? false }
    private var kind: String { entry?.sheet.kind ?? "" }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let problem = work.problem { MbBanner(kind: .error, text: problem) }
                if let entry {
                    Text(verbatim: "\(sheetName(entry.sheet.number, l10n, digits)) · \(entry.sheet.teacher)")
                        .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                    if saved { MbBanner(kind: .success, text: l10n.t("paper-notice-saved")) }
                    if open { content(entry) }
                }
            }
            .padding(Tokens.Space.s3)
        }
        .background(theme.colors.bg)
        .safeAreaInset(edge: .bottom) {
            if open {
                PaperFoot {
                    MbButton(l10n.t("paper-save"), icon: "check", size: .wide, loading: work.busy) {
                        work.run(l10n.t("paper-error-register")) {
                            switch kind {
                            case "exercises":
                                let ex = (!newTitle.isEmpty && !newSubject.isEmpty && !newDue.isEmpty)
                                    ? [PaperNewExercise(title: newTitle, subject: newSubject, due: newDue)] : []
                                try await calls.saveExercises(sheetId, batch: batch, keepOpen: keep, handedIn: handedIn, newExercises: ex)
                            case "term":
                                try await calls.saveTerm(sheetId, batch: batch, keepOpen: keep, rows: termRows)
                            case "availability":
                                try await calls.saveAvailability(sheetId, batch: batch, keepOpen: keep, windows: slotsToWindows(availSlots))
                            default: break
                            }
                            saved = true
                        }
                    }
                }
            }
        }
        .navigationTitle(entry?.sheet.name ?? l10n.t("paper-title"))
        .navigationBarTitleDisplayMode(.inline)
        .task {
            do {
                let loaded = try await calls.extras(sheetId)
                for w in loaded.windows ?? [] {
                    guard let s = Int(w.start.prefix(2)), let e = Int(w.end.prefix(2)) else { continue }
                    for h in s..<e { availSlots.insert("\(w.weekday):\(h)") }
                }
                entry = loaded
            } catch is CancellationError {} catch {
                work.problem = l10n.t("paper-error-register")
            }
        }
    }

    @ViewBuilder private func content(_ entry: PaperExtrasEntry) -> some View {
        switch kind {
        case "exercises":
            let pupils = entry.students ?? []
            let exs = entry.exercises ?? []
            ForEach(pupils) { pupil in
                let already = Set(pupil.row?.handed_in ?? [])
                MbListCard {
                    VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                        Text(verbatim: pupil.name).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                        ForEach(exs) { ex in
                            let done = already.contains(ex.id)
                            let binding = Binding<Bool>(
                                get: { done || (handedIn[pupil.id]?.contains(ex.id) ?? false) },
                                set: { on in
                                    guard !done else { return }
                                    var set = handedIn[pupil.id] ?? []
                                    if on { set.insert(ex.id) } else { set.remove(ex.id) }
                                    handedIn[pupil.id] = set
                                }
                            )
                            MbCheckbox(label: "\(ex.title) · \(ex.due)", isOn: binding)
                        }
                    }
                    .padding(Tokens.Space.s3)
                }
            }
            MbListCard {
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    Text(verbatim: l10n.t("paper-exercises-new")).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    MbTextField(label: l10n.t("paper-exercises-title"), text: $newTitle)
                    MbTextField(label: l10n.t("paper-exercises-subject"), text: $newSubject)
                    MbTextField(label: l10n.t("paper-exercises-due"), text: $newDue)
                }
                .padding(Tokens.Space.s3)
            }
        case "term":
            let pupils = entry.students ?? []
            if !pupils.isEmpty {
                let index = min(max(at, 0), pupils.count - 1)
                let pupil = pupils[index]
                let row = termRows[pupil.id] ?? PaperTermRowInput()
                let labels = entry.labels ?? []
                let pWell = entry.group_prefixes?.first ?? l10n.t("paper-term-group-well")
                let pImprove = (entry.group_prefixes?.count ?? 0) > 1 ? entry.group_prefixes![1] : l10n.t("paper-term-group-improve")
                let pHome = (entry.group_prefixes?.count ?? 0) > 2 ? entry.group_prefixes![2] : l10n.t("paper-term-group-home")
                Text(verbatim: l10n.t("paper-pupil-of", digits.format("\(index + 1)"), digits.format("\(pupils.count)")))
                    .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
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
                        MbTextField(label: l10n.t("paper-term-goal-new"), text: Binding(
                            get: { row.goalNew }, set: { var u = row; u.goalNew = $0; termRows[pupil.id] = u }
                        ))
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
            Text(verbatim: l10n.t("paper-availability-hint")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            let hours = entry.hours ?? []
            ForEach(entry.days ?? []) { day in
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
        MbCheckbox(label: l10n.t("paper-keep-open"), isOn: $keep)
    }
}

struct PaperChoicesView: View {
    let calls: PaperCalls

    @State private var work = PaperWork()
    @State private var labels: [String] = Array(repeating: "", count: 9)
    @State private var saved = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let problem = work.problem { MbBanner(kind: .error, text: problem) }
                if saved { MbBanner(kind: .success, text: l10n.t("paper-choices-saved")) }
                Text(verbatim: l10n.t("paper-choices-hint")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                ForEach([
                    (l10n.t("paper-term-group-well"), 0..<3),
                    (l10n.t("paper-term-group-improve"), 3..<6),
                    (l10n.t("paper-term-group-home"), 6..<9),
                ], id: \.0) { heading, range in
                    MbListCard {
                        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                            Text(verbatim: heading).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                            ForEach(Array(range), id: \.self) { i in
                                MbTextField(label: heading, text: Binding(
                                    get: { labels[i] }, set: { labels[i] = $0 }
                                ))
                            }
                        }
                        .padding(Tokens.Space.s3)
                    }
                }
            }
            .padding(Tokens.Space.s3)
        }
        .background(theme.colors.bg)
        .safeAreaInset(edge: .bottom) {
            PaperFoot {
                MbButton(l10n.t("paper-save"), icon: "check", size: .wide, loading: work.busy) {
                    work.run(l10n.t("paper-choices-error")) {
                        saved = false
                        try await calls.setChoices(labels.map { $0.trimmingCharacters(in: .whitespaces) })
                        saved = true
                    }
                }
            }
        }
        .navigationTitle(l10n.t("paper-choices-title"))
        .navigationBarTitleDisplayMode(.inline)
        .task {
            do {
                let loaded = try await calls.choices()
                if loaded.count == 9 { labels = loaded }
            } catch is CancellationError {} catch {
                work.problem = l10n.t("paper-choices-error")
            }
        }
    }
}
