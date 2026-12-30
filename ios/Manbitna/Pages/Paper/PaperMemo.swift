import SwiftUI

/// Recitation and start sheets typed on the phone (061 T034). Android: `paper/PaperMemoScreen.kt`.

struct PaperChoice: Decodable, Sendable { let value: String; let label: String }

/// A pupil of the sheet, with what it printed for them; `row` is a start sheet's current choice.
struct PaperMemoPupil: Decodable, Sendable, Identifiable {
    struct Shown: Decodable, Sendable { let new: String?; let review: String?; let owed: Int? }
    struct Current: Decodable, Sendable { struct Unit: Decodable, Sendable { let unit: String; let size: Int? }; let unit: Unit? }
    let id: String
    let name: String
    let open: Bool
    let note: String?
    let suggested: Shown?
    let row: Current?
}

struct PaperMemoSheet: Decodable, Sendable {
    let sheet: PaperSheetRow
    let students: [PaperMemoPupil]
    let note: String?
    let words: [PaperChoice]?
    let units: [PaperChoice]?
    let surahs: [PaperChoice]?
    let page_size: Int?
    let printed_students: [String]?
}

/// What was typed for one pupil; empty fields are not sent.
struct PaperMemoRow: Equatable, Sendable {
    var done = "", new = "", review = "", repeats = ""
    var unit = "", size = "", surah = "", verse = ""

    /// A typed number in either digits; something that is no number goes as -1, so the school refuses it.
    static func number(_ typed: String) -> Int? {
        let trimmed = typed.trimmingCharacters(in: .whitespaces)
        guard !trimmed.isEmpty else { return nil }
        let folded = trimmed.map { $0.wholeNumberValue.map(String.init) ?? String($0) }.joined()
        return Int(folded) ?? -1
    }

    func json(_ student: String, start: Bool) -> [String: Any] {
        var out: [String: Any] = ["student_id": student]
        if start {
            if !unit.isEmpty {
                var chosen: [String: Any] = ["unit": unit]
                if let size = Self.number(size) { chosen["size"] = size }
                out["unit"] = chosen
            }
            if let surah = Self.number(surah) {
                var place: [String: Any] = ["surah": surah]
                if let verse = Self.number(verse) { place["verse"] = verse }
                out["start"] = place
            }
        } else {
            if let done = Self.number(done) { out["done"] = done }
            if let repeats = Self.number(repeats) { out["repeat"] = repeats }
            if !new.isEmpty { out["new"] = ["word": new] }
            if !review.isEmpty { out["review"] = ["word": review] }
        }
        return out
    }
}

extension PaperCalls {
    func memo(_ id: String) async throws -> PaperMemoSheet {
        try JSONDecoder().decode(PaperMemoSheet.self, from: await source.page("/paper/sheets/\(id)", query: []))
    }

    /// Saved whole or not at all.
    func saveMemo(_ id: String, batch: String, keepOpen: Bool, start: Bool, rows: [String: PaperMemoRow], fromPhoto: Bool = false) async throws {
        let typed = rows.filter { $0.value != PaperMemoRow() }.map { $0.value.json($0.key, start: start) }
        try await source.put("/paper/sheets/\(id)", json: body(["batch_id": batch, "keep_open": keepOpen, "from_photo": fromPhoto, "rows": typed]))
    }
}

/// One pupil at a time, then the sheet saved whole.
struct PaperMemoView: View {
    let calls: PaperCalls
    let sheetId: String

    @State private var work = PaperWork()
    @State private var memo: PaperMemoSheet?
    @State private var rows: [String: PaperMemoRow] = [:]
    @State private var at = 0
    @State private var keep = false
    @State private var saved = false
    /// The same id on a second send, so a lost answer cannot record the sheet twice.
    @State private var batch = UUID().uuidString.lowercased()
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    private var start: Bool { memo?.sheet.kind == "start" }
    private var open: Bool { memo.map { !saved && $0.note == nil && $0.sheet.state != "entered" } ?? false }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let problem = work.problem { MbBanner(kind: .error, text: problem) }
                if let memo { content(memo) }
            }
            .padding(Tokens.Space.s3)
        }
        .background(theme.colors.bg)
        .safeAreaInset(edge: .bottom) {
            if open {
                PaperFoot {
                    MbButton(l10n.t("paper-save"), icon: "check", size: .wide, loading: work.busy) {
                        work.run(l10n.t("paper-error-register")) {
                            try await calls.saveMemo(sheetId, batch: batch, keepOpen: keep, start: start, rows: rows)
                            saved = true
                        }
                    }
                }
            }
        }
        .navigationTitle(memo?.sheet.name ?? l10n.t("paper-title"))
        .navigationBarTitleDisplayMode(.inline)
        .task { work.run(l10n.t("paper-error-register")) { try await load() } }
    }

    private func load() async throws {
        let loaded = try await calls.memo(sheetId)
        if loaded.sheet.kind == "start" {
            for pupil in loaded.students {
                let unit = pupil.row?.unit
                rows[pupil.id] = PaperMemoRow(unit: unit?.unit ?? "", size: unit?.unit == "verses" ? unit?.size.map(String.init) ?? "" : "")
            }
        }
        memo = loaded
    }

    @ViewBuilder private func content(_ memo: PaperMemoSheet) -> some View {
        Text(verbatim: "\(sheetName(memo.sheet.number, l10n, digits)) · \(memo.sheet.teacher)")
            .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
        if saved { MbBanner(kind: .success, text: l10n.t("paper-notice-saved")) }
        if let note = memo.note { MbBanner(kind: .info, text: note) }
        if open, !memo.students.isEmpty {
            let index = min(at, memo.students.count - 1)
            let pupil = memo.students[index]
            Text(verbatim: l10n.t("paper-pupil-of", digits.format(String(index + 1)), digits.format(String(memo.students.count))))
                .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            MbListCard {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    Text(verbatim: pupil.name).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    if let note = pupil.note { MbBanner(kind: .info, text: note) }
                    if pupil.open { fields(memo, pupil) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(Tokens.Space.s4)
                .id(pupil.id)
            }
            HStack(spacing: Tokens.Space.s2) {
                MbButton(l10n.t("paper-previous-pupil"), variant: .secondary, size: .wide, enabled: index > 0) { at = index - 1 }
                MbButton(l10n.t("paper-next-pupil"), variant: .secondary, size: .wide, enabled: index < memo.students.count - 1) { at = index + 1 }
            }
            if !start { MbCheckbox(label: l10n.t("paper-keep-open"), isOn: $keep) }
        }
    }

    @ViewBuilder private func fields(_ memo: PaperMemoSheet, _ pupil: PaperMemoPupil) -> some View {
        let row = Binding(get: { rows[pupil.id] ?? PaperMemoRow() }, set: { rows[pupil.id] = $0 })
        if start {
            select(l10n.t("progress-unit"), memo.units, row.unit)
            if row.wrappedValue.unit == "verses" { MbTextField(label: l10n.t("progress-unit-size"), text: row.size, kind: .number) }
            select(l10n.t("progress-surah"), memo.surahs, row.surah)
            MbTextField(label: l10n.t("paper-col-verse"), text: row.verse, kind: .number)
        } else {
            if let owed = pupil.suggested?.owed {
                MbTextField(label: l10n.t("paper-done-count"), text: row.done, kind: .number, help: digits.format("/ \(owed)"))
            }
            if let passage = pupil.suggested?.new { select("\(l10n.t("progress-kind-new")): \(passage)", memo.words, row.new) }
            if let passage = pupil.suggested?.review { select("\(l10n.t("paper-col-review")): \(passage)", memo.words, row.review) }
            MbTextField(label: l10n.t("paper-col-next"), text: row.repeats, kind: .number)
        }
    }

    private func select(_ label: String, _ choices: [PaperChoice]?, _ value: Binding<String>) -> some View {
        MbSelect(
            label: label,
            options: [MbOption(id: "", label: l10n.t("action-choose"))] + (choices ?? []).map { MbOption(id: $0.value, label: $0.label) },
            selectedId: value.wrappedValue
        ) { value.wrappedValue = $0 }
    }
}
