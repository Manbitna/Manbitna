import SwiftUI
import UIKit

/// Teachers on paper for the office (061), as the approved mockups draw them. Android: `paper/PaperScreen.kt`.
@MainActor
enum PaperPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard context.route.page == .Paper, let school = context.app.context else { return nil }
        return AnyView(PaperView(
            calls: PaperCalls(source: LiveQueueSource(api: context.app.api, membershipId: school.membershipId)),
            scanned: context.route.prefill["sheet"],
            opened: context.route.prefill["open"],
            printNow: context.route.prefill["print"] != nil,
            printTeacher: context.route.prefill["teacher"]
        ))
    }
}

/// A scanned sheet link, as printed on every page (061 FR-045).
func isSheetCode(_ code: String) -> Bool { code.contains("/p/") }

/// One sheet as a row names it; `chip.kind` is waiting, missing, with_teacher or done; `day` the oldest day still to enter.
struct PaperSheetRow: Decodable, Sendable, Identifiable {
    struct Chip: Decodable, Sendable { let kind: String; let label: String }
    let id: String
    let number: Int
    let name: String
    let teacher: String
    let when: String
    let state: String
    let chip: Chip
    let day: String?
    let kind: String?
}

struct PaperTeacher: Decodable, Sendable, Identifiable {
    let staff_id: String
    let name: String
    let on_paper: Bool
    var id: String { staff_id }
}

struct PaperSheetList: Decodable, Sendable {
    let items: [PaperSheetRow]
    let counts: [String: Int]
    let teachers: [PaperTeacher]
}

private struct PaperCheckedIn: Decodable, Sendable {
    let sheet: PaperSheetRow
    let warnings: [String]
}

private struct PaperEntry: Decodable, Sendable {
    struct Pupil: Decodable, Sendable, Identifiable { let id: String; let name: String }
    struct Session: Decodable, Sendable, Identifiable {
        let id: String
        let day: String
        let state: String
        let landing: Bool?
        let students: [String]?
    }
    let sheet: PaperSheetRow
    let students: [Pupil]
    let sessions: [Session]
}

private struct PaperReview: Decodable, Sendable {
    let present: Int
    let exceptions: Int
    let alerts: Bool
    let sent: Bool
}

/// The paper routes over the school's transport.
struct PaperCalls: Sendable {
    let source: any QueueSource

    func body(_ value: [String: Any]) -> Data? { try? JSONSerialization.data(withJSONObject: value) }

    func list(_ view: String = "waiting") async throws -> PaperSheetList {
        try JSONDecoder().decode(PaperSheetList.self, from: await source.page("/paper/sheets", query: [("view", view)]))
    }

    func resolve(_ code: String) async throws -> PaperSheetRow {
        struct Resolved: Decodable { let sheet: PaperSheetRow }
        let data = try await source.post("/paper/sheets/resolve", json: body(["code": code]))
        return try JSONDecoder().decode(Resolved.self, from: data).sheet
    }

    fileprivate func checkIn(_ code: String) async throws -> PaperCheckedIn {
        try JSONDecoder().decode(PaperCheckedIn.self, from: await source.post("/paper/check-in", json: body(["code": code])))
    }

    func undoReturn(_ id: String) async throws {
        try await source.post("/paper/sheets/\(id)/undo-return", json: body([:]))
    }

    fileprivate func entry(_ id: String) async throws -> PaperEntry {
        try JSONDecoder().decode(PaperEntry.self, from: await source.page("/paper/sheets/\(id)", query: []))
    }

    fileprivate func attendance(
        _ id: String, batch: String, session: String, taken: Bool, preview: Bool, marks: [String: String]
    ) async throws -> PaperReview {
        let exceptions = marks.map { ["student_id": $0.key, "mark": $0.value] }
        return try JSONDecoder().decode(PaperReview.self, from: await source.post("/paper/sheets/\(id)/attendance", json: body([
            "batch_id": batch, "session_id": session, "taken": taken, "preview": preview, "exceptions": exceptions,
        ])))
    }

    func setWork(_ staffId: String, _ on: Bool) async throws {
        try await source.put("/staff/\(staffId)/work", json: body(["on_paper": on]))
    }

    private func printBody(_ week: String, _ staffIds: [String], _ memorise: Bool) -> Data? {
        body(["week": week, "parts": memorise ? ["attendance", "recitation"] : ["attendance"], "staff_ids": staffIds])
    }

    func pages(week: String, staffIds: [String], memorise: Bool = false) async throws -> Int {
        struct Preview: Decodable { let pages: Int }
        let data = try await source.post("/paper/print/preview", json: printBody(week, staffIds, memorise))
        return try JSONDecoder().decode(Preview.self, from: data).pages
    }

    func pdf(week: String, staffIds: [String], memorise: Bool = false) async throws -> Data {
        try await source.post("/paper/print", json: printBody(week, staffIds, memorise))
    }
}

func sheetName(_ number: Int, _ l10n: L10n, _ digits: SchoolDigits) -> String {
    "\(l10n.t("paper-sheet")) \(digits.format(String(format: "%04d", number)))"
}

private struct SheetChip: View {
    let sheet: PaperSheetRow

    var body: some View {
        switch sheet.chip.kind {
        case "missing": MbStatusChip(kind: .absent, label: sheet.chip.label, icon: "triangle-alert")
        case "done": MbStatusChip(kind: .present, label: sheet.chip.label)
        case "with_teacher": MbStatusChip(kind: .neutral, label: sheet.chip.label, icon: "printer")
        default: MbStatusChip(kind: .late, label: sheet.chip.label)
        }
    }
}

/// What the entrance camera shows when it reads a sheet: its name and one tap to its entry.
struct PaperFoundCard: View {
    let sheet: PaperSheetRow
    let onEnter: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        MbListCard {
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                Text(verbatim: sheetName(sheet.number, l10n, digits))
                    .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                Text(verbatim: sheet.name).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                Text(verbatim: "\(sheet.teacher) · \(sheet.chip.label)").mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
                MbButton(sheet.day.map { l10n.t("paper-enter-day", $0) } ?? l10n.t("paper-enter"), icon: "pencil", size: .wide, action: onEnter)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(Tokens.Space.s4)
        }
    }
}

/// One call at a time, with a refusal shown in words.
@MainActor
@Observable
final class PaperWork {
    var problem: String?
    var busy = false

    func run(_ failed: String, _ action: @escaping @MainActor () async throws -> Void) {
        guard !busy else { return }
        busy = true
        problem = nil
        Task {
            do { try await action() } catch is CancellationError {} catch { problem = failed }
            busy = false
        }
    }
}

private struct SheetID: Identifiable, Hashable { let id: String }

/// The sheets, the week's print, and the ways into check-in and entry.
private struct PaperView: View {
    let calls: PaperCalls
    let scanned: String?
    let opened: String?
    let printNow: Bool
    let printTeacher: String?

    @State private var work = PaperWork()
    @State private var list: PaperSheetList?
    @State private var view = "waiting"
    @State private var query = ""
    @State private var open: SheetID?
    @State private var checking = false
    @State private var printing = false
    @State private var askedPrint = false
    @State private var print = PaperPrint()
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let problem = work.problem { MbBanner(kind: .error, text: problem) }
                if let list { sheets(list) }
            }
            .padding(Tokens.Space.s3)
        }
        .background(theme.colors.bg)
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button { view = "waiting"; checking = true } label: {
                    Label { Text(verbatim: l10n.t("paper-check-in")) } icon: { MbIconImage(name: "circle-check", size: 22, color: theme.colors.fg) }
                }
                .labelStyle(.iconOnly)
                .accessibilityIdentifier("paper.check-in")
                Button { printing = true } label: {
                    Label { Text(verbatim: l10n.t("paper-print-title")) } icon: { MbIconImage(name: "printer", size: 22, color: theme.colors.fg) }
                }
                .labelStyle(.iconOnly)
                .accessibilityIdentifier("paper.print")
            }
        }
        .task {
            if let opened { open = SheetID(id: opened) }
            // The task runs again on every return to the list: open the print choices once.
            if printNow, !askedPrint { askedPrint = true; print.who = printTeacher ?? ""; printing = true }
            if let scanned { work.run(l10n.t("paper-error-unknown")) { open = SheetID(id: try await calls.resolve(scanned).id) } }
        }
        .task(id: view) { await load() }
        .navigationDestination(item: $open) { sheet in
            PaperOpenView(calls: calls, sheetId: sheet.id, kind: list?.items.first { $0.id == sheet.id }?.kind).onDisappear { Task { await load() } }
        }
        .navigationDestination(isPresented: $checking) {
            PaperCheckInView(calls: calls).onDisappear { Task { await load() } }
        }
        .mbBottomSheet(isPresented: $printing, title: l10n.t("paper-print-title")) {
            PaperPrintFields(calls: calls, teachers: list?.teachers.filter { $0.on_paper || $0.staff_id == printTeacher } ?? [], model: print)
        } footer: {
            PaperPrintFooter(calls: calls, model: print) {
                printing = false
                Task { await load() }
            } onCancel: { printing = false }
        }
    }

    private func load() async {
        do { list = try await calls.list(view) } catch is CancellationError {} catch { work.problem = l10n.t("paper-error-register") }
    }

    @ViewBuilder private func sheets(_ list: PaperSheetList) -> some View {
        let wanted = query.trimmingCharacters(in: .whitespaces)
        let shown = list.items.filter { wanted.isEmpty || $0.teacher.contains(wanted) || String(format: "%04d", $0.number).contains(wanted) }
        MbListCard {
            MbViewTabs(views: [
                MbViewTab(key: "waiting", label: l10n.t("paper-views-waiting"), count: list.counts["waiting"]),
                MbViewTab(key: "not_returned", label: l10n.t("paper-state-not-returned"), count: list.counts["not_returned"]),
                MbViewTab(key: "unprinted", label: l10n.t("paper-views-unprinted"), count: list.counts["unprinted"]),
                MbViewTab(key: "entered", label: l10n.t("paper-state-entered"), count: list.counts["entered"]),
            ], selected: view) { view = $0 }
            MbSearchField(label: l10n.t("paper-search"), query: $query, showsLabel: false)
                .padding(.horizontal, Tokens.Space.s3).padding(.vertical, Tokens.Space.s2)
            if shown.isEmpty { MbEmptyState(text: l10n.t("paper-sheets-empty")) }
            ForEach(shown) { sheet in
                MbListRow(
                    primary: sheet.name, secondary: "\(sheet.teacher) · \(sheet.when)",
                    showDivider: sheet.id != shown.last?.id, onTap: { open = SheetID(id: sheet.id) }, dataRow: true,
                    leading: { EmptyView() }, trailing: { SheetChip(sheet: sheet) }
                )
                .accessibilityIdentifier("paper.sheet")
            }
        }
    }
}

/// What the week's print holds between its sheet and its footer.
@MainActor
@Observable
private final class PaperPrint {
    var week = "this"
    var who = ""
    var attendance = true
    var memorise = false
    var pages: Int?
    let work = PaperWork()

    var day: String {
        let format = DateFormatter()
        format.calendar = Calendar(identifier: .gregorian)
        format.locale = Locale(identifier: "en_US_POSIX")
        format.dateFormat = "yyyy-MM-dd"
        return format.string(from: Date().addingTimeInterval(week == "next" ? 7 * 86400 : 0))
    }

    var staff: [String] { who.isEmpty ? [] : [who] }
}

/// The week's sheets: which week, whose, what, and how many pages before printing.
private struct PaperPrintFields: View {
    let calls: PaperCalls
    let teachers: [PaperTeacher]
    @Bindable var model: PaperPrint
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if let problem = model.work.problem { MbBanner(kind: .error, text: problem) }
            if teachers.isEmpty { MbBanner(kind: .info, text: l10n.t("paper-none-on-paper")) }
            HStack(alignment: .top, spacing: Tokens.Space.s2) {
                MbSelect(
                    label: l10n.t("paper-week"),
                    options: [MbOption(id: "this", label: l10n.t("paper-this-week")), MbOption(id: "next", label: l10n.t("paper-next-week"))],
                    selectedId: model.week
                ) { model.week = $0 }
                MbSelect(
                    label: l10n.t("paper-teachers"),
                    options: [MbOption(id: "", label: l10n.t("paper-all-teachers", teachers.filter(\.on_paper).count))]
                        + teachers.map { MbOption(id: $0.staff_id, label: $0.name) },
                    selectedId: model.who
                ) { model.who = $0 }
            }
            VStack(alignment: .leading, spacing: 0) {
                MbCheckbox(label: l10n.t("paper-kind-attendance"), isOn: $model.attendance)
                Text(verbatim: l10n.t("paper-part-attendance-hint")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                MbCheckbox(label: l10n.t("paper-print-memorise"), isOn: $model.memorise)
            }
        }
        .padding(Tokens.Space.s3)
        .task(id: model.week + model.who + String(model.memorise)) {
            model.pages = nil
            model.pages = try? await calls.pages(week: model.day, staffIds: model.staff, memorise: model.memorise)
        }
    }
}

private struct PaperPrintFooter: View {
    let calls: PaperCalls
    let model: PaperPrint
    let onPrinted: () -> Void
    let onCancel: () -> Void
    @Environment(\.l10n) private var l10n

    var body: some View {
        HStack(spacing: Tokens.Space.s2) {
            MbButton(l10n.t("action-cancel"), variant: .secondary, size: .wide, action: onCancel)
            MbButton(
                l10n.t("paper-print-pages", model.pages ?? 0), icon: "printer", size: .wide, loading: model.work.busy,
                enabled: model.attendance && (model.pages ?? 0) > 0
            ) {
                model.work.run(l10n.t("paper-error-register")) {
                    let controller = UIPrintInteractionController.shared
                    controller.printingItem = try await calls.pdf(week: model.day, staffIds: model.staff, memorise: model.memorise)
                    controller.present(animated: true)
                    onPrinted()
                }
            }
        }
        .padding(Tokens.Space.s3)
    }
}

/// The one action held at the foot of a page.
struct PaperFoot<Content: View>: View {
    @ViewBuilder var content: () -> Content
    @Environment(\.mbTheme) private var theme

    var body: some View {
        content().padding(Tokens.Space.s3).frame(maxWidth: .infinity).background(theme.colors.raised)
    }
}

/// «استلام الأوراق»: scan the returned pile one sheet after another and see what is missing.
private struct PaperCheckInView: View {
    let calls: PaperCalls

    @State private var work = PaperWork()
    @State private var pile: [PaperSheetRow] = []
    @State private var last: PaperSheetRow?
    @State private var warnings: [String] = []
    @Environment(\.dismiss) private var dismiss
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let problem = work.problem { MbBanner(kind: .error, text: problem) }
                camera
                ForEach(warnings, id: \.self) { MbBanner(kind: .warning, text: $0) }
                returned
            }
            .padding(Tokens.Space.s3)
        }
        .background(theme.colors.bg)
        .safeAreaInset(edge: .bottom) {
            PaperFoot { MbButton(l10n.t("paper-done"), size: .wide) { dismiss() } }
        }
        .navigationTitle(l10n.t("paper-check-in"))
        .navigationBarTitleDisplayMode(.inline)
        .task { work.run(l10n.t("paper-error-register")) { try await load() } }
    }

    private var camera: some View {
        ZStack(alignment: .bottom) {
            Color.black.opacity(0.88)
            CameraScanner(
                active: scenePhase == .active, front: false,
                onCode: { code in
                    guard isSheetCode(code) else { return }
                    work.run(l10n.t("paper-error-unknown")) {
                        let done = try await calls.checkIn(code)
                        last = done.sheet
                        warnings = done.warnings
                        try await load()
                    }
                },
                onProblem: { _ in },
                onSwitchable: { _ in }
            )
            if let last {
                HStack(spacing: Tokens.Space.s1) {
                    MbIconImage(name: "circle-check", size: 18, color: .white)
                    Text(verbatim: l10n.t("paper-scanned-back", last.name)).mbText(theme.type.small).foregroundStyle(.white)
                }
                .padding(Tokens.Space.s3)
            }
        }
        .frame(height: 250)
        .clipShape(RoundedRectangle(cornerRadius: theme.radius.card))
    }

    private var returned: some View {
        let back = pile.filter { $0.state == "returned" }.count
        let rows = pile.sorted { ($0.state == "returned" ? 1 : 0) < ($1.state == "returned" ? 1 : 0) }
        return MbListCard {
            HStack {
                Text(verbatim: l10n.t("paper-returned-count", digits.format(String(back)), digits.format(String(pile.count))))
                    .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                Spacer()
                if let last {
                    Button {
                        work.run(l10n.t("paper-error-register")) {
                            try await calls.undoReturn(last.id)
                            self.last = nil
                            warnings = []
                            try await load()
                        }
                    } label: {
                        Text(verbatim: l10n.t("paper-undo-last")).mbText(theme.type.body).foregroundStyle(theme.colors.mainText)
                    }
                }
            }
            .padding(Tokens.Space.s4)
            ForEach(rows) { sheet in
                MbListRow(
                    primary: sheet.name, secondary: sheet.teacher, showDivider: sheet.id != rows.last?.id, dataRow: true,
                    leading: { EmptyView() },
                    trailing: {
                        if sheet.state == "returned" {
                            MbStatusChip(kind: .present, label: l10n.t("paper-chip-back"))
                        } else {
                            MbStatusChip(kind: .absent, label: l10n.t("paper-state-not-returned"), icon: "triangle-alert")
                        }
                    }
                )
            }
        }
    }

    private func load() async throws {
        pile = try await calls.list().items.filter { $0.state == "returned" || $0.state == "not_returned" }
    }
}

/// The entry a sheet's kind calls for. A scanned sheet the list has not named yet is asked what it is.
private struct PaperOpenView: View {
    let calls: PaperCalls
    let sheetId: String
    @State var kind: String?
    @State private var work = PaperWork()
    @Environment(\.l10n) private var l10n

    var body: some View {
        switch kind {
        case "recitation", "start": PaperMemoView(calls: calls, sheetId: sheetId)
        case nil:
            VStack {
                if let problem = work.problem { MbBanner(kind: .error, text: problem) }
            }
            .padding(Tokens.Space.s3)
            .task { work.run(l10n.t("paper-error-register")) { kind = try await calls.memo(sheetId).sheet.kind ?? "attendance" } }
        default: PaperEntryView(calls: calls, sheetId: sheetId)
        }
    }
}

/// One day of a sheet: the week's days, the register the app already has, then a review before sending.
private struct PaperEntryView: View {
    let calls: PaperCalls
    let sheetId: String

    @State private var work = PaperWork()
    @State private var entry: PaperEntry?
    @State private var picked: String?
    @State private var marks: [String: String] = [:]
    @State private var review: PaperReview?
    @State private var reviewing = false
    @State private var taken = false
    /// The same id on a second send, so a lost answer cannot record the day twice.
    @State private var batch = UUID().uuidString.lowercased()
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    private var session: PaperEntry.Session? { entry?.sessions.first { $0.id == picked } }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let problem = work.problem { MbBanner(kind: .error, text: problem) }
                if let entry { content(entry) }
            }
            .padding(Tokens.Space.s3)
        }
        .background(theme.colors.bg)
        .safeAreaInset(edge: .bottom) {
            if let session, session.state == "open" {
                PaperFoot {
                    MbButton(l10n.t("paper-review-send"), icon: "clipboard-check", size: .wide, loading: work.busy) {
                        // The preview writes nothing; the teacher's last row is confirmed on the review itself.
                        work.run(l10n.t("paper-error-register")) {
                            taken = false
                            review = try await calls.attendance(sheetId, batch: batch, session: session.id, taken: true, preview: true, marks: marks)
                            reviewing = true
                        }
                    }
                }
            }
        }
        .navigationTitle(entry?.sheet.name ?? l10n.t("paper-title"))
        .navigationBarTitleDisplayMode(.inline)
        .task { work.run(l10n.t("paper-error-register")) { try await load() } }
        .mbBottomSheet(isPresented: $reviewing, title: l10n.t("paper-review")) {
            if let review {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    if let problem = work.problem { MbBanner(kind: .error, text: problem) }
                    Text(verbatim: l10n.t("paper-review-counts", digits.format(String(review.present)), digits.format(String(review.exceptions))))
                        .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    MbBanner(kind: .info, text: l10n.t(review.alerts ? "paper-review-alerts" : "paper-review-quiet"))
                    MbCheckbox(label: l10n.t("paper-taken"), isOn: $taken)
                }
                .padding(Tokens.Space.s4)
            }
        } footer: {
            MbButton(l10n.t("paper-confirm"), size: .wide, loading: work.busy, enabled: taken) { send() }
                .padding(Tokens.Space.s3)
        }
    }

    @ViewBuilder private func content(_ entry: PaperEntry) -> some View {
        HStack(spacing: Tokens.Space.s1) {
            MbIconImage(name: "file-text", size: 16, color: theme.colors.fg2)
            Text(verbatim: "\(sheetName(entry.sheet.number, l10n, digits)) · \(entry.sheet.teacher)")
                .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
        }
        ScrollView(.horizontal, showsIndicators: false) {
        HStack(spacing: Tokens.Space.s1) {
            ForEach(entry.sessions) { day in
                Button { pick(day.id) } label: {
                    HStack(spacing: Tokens.Space.s1) {
                        Text(verbatim: day.day).mbText(theme.type.small).fixedSize()
                        if day.state == "sent" { MbIconImage(name: "check", size: 14, color: theme.colors.fg2) }
                    }
                    .foregroundStyle(day.id == picked ? theme.colors.mainText : theme.colors.fg2)
                    .padding(.horizontal, Tokens.Space.s2).padding(.vertical, Tokens.Space.s3)
                    .background(day.id == picked ? theme.colors.mainTint : .clear, in: RoundedRectangle(cornerRadius: theme.radius.control))
                    .opacity(day.state == "upcoming" || day.state == "cancelled" ? 0.5 : 1)
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(day.id == picked ? .isSelected : [])
            }
        }
        }
        switch session?.state {
        case "sent": MbBanner(kind: .success, text: l10n.t("paper-day-sent"))
        case "cancelled": MbBanner(kind: .info, text: l10n.t("paper-error-cancelled"))
        case "upcoming": MbBanner(kind: .info, text: l10n.t("paper-error-upcoming"))
        case "open":
            let roster = Set(session?.students ?? [])
            let pupils = entry.students.filter { roster.contains($0.id) }
            MbListCard {
                ForEach(pupils) { pupil in
                    MbRegisterRow(
                        studentName: pupil.name, mark: mark(marks[pupil.id]), showDivider: pupil.id != pupils.last?.id
                    ) { value in
                        marks[pupil.id] = key(value)
                    }
                    .padding(.horizontal, Tokens.Space.s4).padding(.bottom, Tokens.Space.s3)
                }
            }
        default: EmptyView()
        }
    }

    private func mark(_ key: String?) -> MbAttendanceMark {
        switch key {
        case "absent": .absent
        case "late": .late
        case "excused": .excused
        default: .present
        }
    }

    private func key(_ mark: MbAttendanceMark?) -> String? {
        switch mark {
        case .absent: "absent"
        case .late: "late"
        case .excused: "excused"
        default: nil
        }
    }

    private func pick(_ id: String) {
        picked = id
        marks = [:]
        batch = UUID().uuidString.lowercased()
    }

    private func load() async throws {
        let loaded = try await calls.entry(sheetId)
        entry = loaded
        if picked == nil {
            picked = (loaded.sessions.first { $0.landing == true } ?? loaded.sessions.first { $0.state == "open" })?.id
        }
    }

    private func send() {
        guard let session else { return }
        work.run(l10n.t("paper-error-register")) {
            _ = try await calls.attendance(sheetId, batch: batch, session: session.id, taken: taken, preview: false, marks: marks)
            reviewing = false
            marks = [:]
            picked = nil
            batch = UUID().uuidString.lowercased()
            try await load()
        }
    }
}
