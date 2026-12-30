import SwiftUI
import UIKit

/// Teachers on paper for the office (059). Android: `paper/PaperScreen.kt`.
@MainActor
enum PaperPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard context.route.page == .Paper, let school = context.app.context else { return nil }
        return AnyView(PaperView(
            source: LiveQueueSource(api: context.app.api, membershipId: school.membershipId),
            scanned: context.route.prefill["sheet"]
        ))
    }
}

/// A scanned sheet link, as printed on every page (059 FR-045).
func isSheetCode(_ code: String) -> Bool { code.contains("/p/") }

private struct PaperSheetRow: Decodable, Sendable, Identifiable {
    let id: String
    let number: Int
    let teacher: String
    let group: String?
    let period: String
    let state: String
    let state_label: String?
}

private struct Teacher: Decodable, Sendable, Identifiable {
    let staff_id: String
    let name: String
    let on_paper: Bool
    var id: String { staff_id }
}

private struct SheetList: Decodable, Sendable {
    let items: [PaperSheetRow]
    let teachers: [Teacher]
}

private struct CheckedIn: Decodable, Sendable {
    let sheet: PaperSheetRow
    let returned: Int
    let expected: Int
    let warnings: [String]
}

private struct Entry: Decodable, Sendable {
    struct Pupil: Decodable, Sendable, Identifiable { let id: String; let name: String }
    struct Session: Decodable, Sendable, Identifiable {
        let id: String
        let label: String
        let state: String
        let landing: Bool?
        let students: [String]?
    }
    let sheet: PaperSheetRow
    let students: [Pupil]
    let sessions: [Session]
}

private struct Review: Decodable, Sendable {
    let present: Int
    let exceptions: Int
    let alerts: Bool
    let sent: Bool
}

private func payload(_ value: [String: Any]) -> Data? { try? JSONSerialization.data(withJSONObject: value) }

/// Who works on paper, the week's sheets, and checking the returned pile in with the camera.
private struct PaperView: View {
    let source: any QueueSource
    let scanned: String?

    @State private var list: SheetList?
    @State private var checked: CheckedIn?
    @State private var open: PaperSheetRow?
    @State private var scanning = false
    @State private var number = ""
    @State private var problem: String?
    @State private var busy = false
    @Environment(\.l10n) private var l10n

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let problem { MbBanner(kind: .error, text: problem) }
                if let checked {
                    MbBanner(kind: .success, text: "\(checked.sheet.number) · \(checked.sheet.teacher). "
                        + l10n.t("paper-check-in-count", String(checked.returned), String(checked.expected)))
                    ForEach(checked.warnings, id: \.self) { MbBanner(kind: .warning, text: $0) }
                    MbButton(l10n.t("paper-review")) { open = checked.sheet }
                }
                MbButton(l10n.t("paper-check-in-scan"), icon: "camera") { scanning.toggle() }
                if scanning {
                    CameraScanner(
                        active: open == nil, front: false,
                        onCode: { code in if isSheetCode(code) { run { try await checkIn(["code": code]) } } },
                        onProblem: { _ in scanning = false },
                        onSwitchable: { _ in }
                    )
                    .frame(height: 280)
                    .clipShape(RoundedRectangle(cornerRadius: 16))
                }
                MbTextField(label: l10n.t("paper-number"), text: $number, kind: .ltr)
                MbButton(l10n.t("paper-check-in-add"), variant: .secondary, loading: busy) {
                    guard let n = Int(number.trimmingCharacters(in: .whitespaces)) else { return }
                    run { try await checkIn(["number": n]); number = "" }
                }
                if let list { sheets(list) }
            }
            .padding(Tokens.Space.s4)
        }
        .task {
            run {
                try await load()
                if let scanned { try await checkIn(["code": scanned]) }
            }
        }
        .navigationDestination(isPresented: Binding(get: { open != nil }, set: { if !$0 { open = nil; run { try await load() } } })) {
            if let open { PaperEntryView(source: source, sheetId: open.id) }
        }
    }

    @ViewBuilder private func sheets(_ list: SheetList) -> some View {
        MbSectionHeader(text: l10n.t("paper-sheets"))
        ForEach(list.items) { sheet in
            MbListRow(
                primary: "\(sheet.number) · \(sheet.teacher)",
                secondary: [sheet.group, sheet.period, sheet.state_label].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · "),
                onTap: { open = sheet }
            )
            if sheet.state == "returned" {
                MbButton(l10n.t("paper-check-in-undo"), variant: .secondary) {
                    run {
                        try await source.post("/paper/sheets/\(sheet.id)/undo-return", json: payload([:]))
                        checked = nil
                        try await load()
                    }
                }
            }
        }
        MbSectionHeader(text: l10n.t("paper-way-of-working"))
        ForEach(list.teachers) { teacher in
            MbSwitch(
                label: "\(teacher.name) · \(l10n.t("paper-on-paper"))",
                isOn: Binding(get: { teacher.on_paper }, set: { on in run { try await setWork(teacher.staff_id, on) } })
            )
        }
        if list.teachers.contains(where: \.on_paper) {
            MbButton(l10n.t("paper-print-week"), loading: busy) { run { try await print() } }
        }
    }

    private func run(_ action: @escaping @MainActor () async throws -> Void) {
        guard !busy else { return }
        busy = true
        problem = nil
        Task {
            do { try await action() } catch { problem = l10n.t("paper-error-unknown") }
            busy = false
        }
    }

    private func load() async throws {
        list = try JSONDecoder().decode(SheetList.self, from: await source.page("/paper/sheets", query: []))
    }

    private func checkIn(_ value: [String: Any]) async throws {
        checked = try JSONDecoder().decode(CheckedIn.self, from: await source.post("/paper/check-in", json: payload(value)))
        try await load()
    }

    /// PUT has no queue helper: the two ways of working go through the same transport.
    private func setWork(_ staffId: String, _ on: Bool) async throws {
        try await source.put("/staff/\(staffId)/work", json: payload(["on_paper": on]))
        try await load()
    }

    private func print() async throws {
        let format = DateFormatter()
        format.locale = Locale(identifier: "en_US_POSIX")
        format.dateFormat = "yyyy-MM-dd"
        let pdf = try await source.post("/paper/print", json: payload(["week": format.string(from: Date()), "parts": ["attendance"]]))
        let controller = UIPrintInteractionController.shared
        controller.printingItem = pdf
        controller.present(animated: true)
        try await load()
    }
}

/// One day of a sheet: the exceptions as written, a review, then the send.
private struct PaperEntryView: View {
    let source: any QueueSource
    let sheetId: String

    @State private var entry: Entry?
    @State private var picked: String?
    @State private var taken = false
    @State private var marks: [String: String] = [:]
    @State private var review: Review?
    @State private var problem: String?
    @State private var busy = false
    /// The same id on a second send, so a lost answer cannot record the day twice.
    @State private var batch = UUID().uuidString.lowercased()
    @Environment(\.l10n) private var l10n

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let problem { MbBanner(kind: .error, text: problem) }
                if let entry { content(entry) }
            }
            .padding(Tokens.Space.s4)
        }
        .task { run { try await load() } }
    }

    @ViewBuilder private func content(_ entry: Entry) -> some View {
        MbSectionHeader(text: "\(entry.sheet.number) · \(entry.sheet.teacher)")
        ForEach(entry.sessions) { session in
            MbListRow(
                primary: session.label,
                secondary: note(session.state),
                selected: session.id == picked,
                onTap: { pick(session.id) }
            )
        }
        if let session = entry.sessions.first(where: { $0.id == picked }), session.state == "open" {
            MbCheckbox(label: l10n.t("paper-taken"), isOn: Binding(get: { taken }, set: { taken = $0; review = nil }))
            let roster = Set(session.students ?? [])
            ForEach(entry.students.filter { roster.contains($0.id) }) { pupil in
                MbListRow(primary: pupil.name, showDivider: false)
                MbSegmented(
                    options: ["present", "absent", "late", "excused"].map { MbOption(id: $0, label: l10n.t("paper-mark-\($0)")) },
                    selectedId: marks[pupil.id] ?? "present"
                ) { mark in
                    marks[pupil.id] = mark == "present" ? nil : mark
                    review = nil
                }
            }
            if let review {
                MbBanner(kind: .info, text: l10n.t("paper-review-counts", String(review.present), String(review.exceptions)))
                MbBanner(kind: .warning, text: l10n.t(review.alerts ? "paper-review-alerts" : "paper-review-quiet"))
            }
            MbButton(l10n.t(review == nil ? "paper-review" : "paper-confirm"), loading: busy) {
                run { try await send(session.id) }
            }
        }
    }

    private func note(_ state: String) -> String? {
        switch state {
        case "sent": l10n.t("paper-day-sent")
        case "cancelled": l10n.t("paper-error-cancelled")
        case "upcoming": l10n.t("paper-error-upcoming")
        default: nil
        }
    }

    private func pick(_ id: String) {
        picked = id
        reset()
    }

    private func reset() {
        marks = [:]
        taken = false
        review = nil
        batch = UUID().uuidString.lowercased()
    }

    private func run(_ action: @escaping @MainActor () async throws -> Void) {
        guard !busy else { return }
        busy = true
        problem = nil
        Task {
            do { try await action() } catch { problem = l10n.t("paper-error-register") }
            busy = false
        }
    }

    private func load() async throws {
        let loaded = try JSONDecoder().decode(Entry.self, from: await source.page("/paper/sheets/\(sheetId)", query: []))
        entry = loaded
        if picked == nil {
            picked = (loaded.sessions.first { $0.landing == true } ?? loaded.sessions.first { $0.state == "open" })?.id
        }
    }

    private func send(_ sessionId: String) async throws {
        let exceptions = marks.map { ["student_id": $0.key, "mark": $0.value] }
        let answer = try await source.post("/paper/sheets/\(sheetId)/attendance", json: payload([
            "batch_id": batch, "session_id": sessionId, "taken": taken, "preview": review == nil, "exceptions": exceptions,
        ]))
        let done = try JSONDecoder().decode(Review.self, from: answer)
        if done.sent {
            picked = nil
            reset()
            try await load()
        } else {
            review = done
        }
    }
}
