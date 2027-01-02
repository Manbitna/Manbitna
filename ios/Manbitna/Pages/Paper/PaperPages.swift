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
    let layout: Int?
    let pages: Int?
    let replaced_by: String?
    let replaced_by_number: Int?
    let replaced_on: String?
}

struct PaperForm: Decodable, Sendable {
    let kind: String
    let staff_id: String?
    let teacher: String?
}

struct PaperResolved: Decodable, Sendable {
    let sheet: PaperSheetRow?
    let page: Int?
    let warnings: [String]?
    let session_id: String?
    let entry: PaperEntry?
    let memo: PaperMemoSheet?
    let extras: PaperExtrasEntry?
    let form: PaperForm?

    private enum CodingKeys: String, CodingKey {
        case sheet, page, warnings, session_id, entry, form
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        sheet = try c.decodeIfPresent(PaperSheetRow.self, forKey: .sheet)
        page = try c.decodeIfPresent(Int.self, forKey: .page)
        warnings = try c.decodeIfPresent([String].self, forKey: .warnings)
        session_id = try c.decodeIfPresent(String.self, forKey: .session_id)
        form = try c.decodeIfPresent(PaperForm.self, forKey: .form)
        let isMemo = sheet?.kind == "recitation" || sheet?.kind == "start"
        let isExtras = sheet?.kind == "exercises" || sheet?.kind == "term" || sheet?.kind == "availability"
        if isMemo {
            entry = nil
            memo = try c.decodeIfPresent(PaperMemoSheet.self, forKey: .entry)
            extras = nil
        } else if isExtras {
            entry = nil
            memo = nil
            extras = try c.decodeIfPresent(PaperExtrasEntry.self, forKey: .entry)
        } else {
            entry = try c.decodeIfPresent(PaperEntry.self, forKey: .entry)
            memo = nil
            extras = nil
        }
    }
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

struct PaperEntry: Decodable, Sendable {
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
    let page_size: Int?
    let printed_students: [String]?
}

struct PaperReview: Decodable, Sendable {
    let present: Int
    let exceptions: Int
    let alerts: Bool
    let sent: Bool
    let from_photo: Bool?
    let source_label: String?
}

/// The paper routes over the school's transport.
struct PaperCalls: Sendable {
    let source: any QueueSource

    func body(_ value: [String: Any]) -> Data? { try? JSONSerialization.data(withJSONObject: value) }

    func list(_ view: String = "waiting") async throws -> PaperSheetList {
        try JSONDecoder().decode(PaperSheetList.self, from: await source.page("/paper/sheets", query: [("view", view)]))
    }

    func resolve(_ code: String) async throws -> PaperSheetRow {
        guard let sheet = try await resolveFull(code).sheet else { throw URLError(.resourceUnavailable) }
        return sheet
    }

    func resolveFull(_ code: String, includeEntry: Bool = false) async throws -> PaperResolved {
        var payload: [String: Any] = ["code": code]
        if includeEntry { payload["include_entry"] = true }
        let data = try await source.post("/paper/sheets/resolve", json: body(payload))
        return try JSONDecoder().decode(PaperResolved.self, from: data)
    }

    fileprivate func checkIn(_ code: String) async throws -> PaperCheckedIn {
        try JSONDecoder().decode(PaperCheckedIn.self, from: await source.post("/paper/check-in", json: body(["code": code])))
    }

    func undoReturn(_ id: String) async throws {
        try await source.post("/paper/sheets/\(id)/undo-return", json: body([:]))
    }

    func entry(_ id: String) async throws -> PaperEntry {
        try JSONDecoder().decode(PaperEntry.self, from: await source.page("/paper/sheets/\(id)", query: []))
    }

    func attendance(
        _ id: String, batch: String, session: String, taken: Bool, preview: Bool, marks: [String: String], fromPhoto: Bool = false
    ) async throws -> PaperReview {
        let exceptions = marks.map { ["student_id": $0.key, "mark": $0.value] }
        return try JSONDecoder().decode(PaperReview.self, from: await source.post("/paper/sheets/\(id)/attendance", json: body([
            "batch_id": batch, "session_id": session, "taken": taken, "preview": preview, "from_photo": fromPhoto, "exceptions": exceptions,
        ])))
    }

    func setWork(_ staffId: String, _ on: Bool) async throws {
        try await source.put("/staff/\(staffId)/work", json: body(["on_paper": on]))
    }

    private func printBody(_ week: String, _ staffIds: [String], _ memorise: Bool, _ exercises: Bool, _ term: Bool, _ availability: Bool) -> Data? {
        var parts = ["attendance"]
        if memorise { parts.append("recitation") }
        if exercises { parts.append("exercises") }
        if term { parts.append("term") }
        if availability { parts.append("availability") }
        return body(["week": week, "parts": parts, "staff_ids": staffIds])
    }

    func pages(week: String, staffIds: [String], memorise: Bool = false, exercises: Bool = false, term: Bool = false, availability: Bool = false) async throws -> PaperPrintCount {
        let data = try await source.post("/paper/print/preview", json: printBody(week, staffIds, memorise, exercises, term, availability))
        return try JSONDecoder().decode(PaperPrintCount.self, from: data)
    }

    func pdf(week: String, staffIds: [String], memorise: Bool = false, exercises: Bool = false, term: Bool = false, availability: Bool = false) async throws -> Data {
        try await source.post("/paper/print", json: printBody(week, staffIds, memorise, exercises, term, availability))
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
    @State private var editingChoices = false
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
                Button { editingChoices = true } label: {
                    Label { Text(verbatim: l10n.t("paper-choices-title")) } icon: { MbIconImage(name: "settings", size: 22, color: theme.colors.fg) }
                }
                .labelStyle(.iconOnly)
                .accessibilityIdentifier("paper.choices")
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
        .navigationDestination(isPresented: $editingChoices) {
            PaperChoicesView(calls: calls)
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

/// What a print would make, and the dates of its week (068 FR-010).
struct PaperPrintCount: Decodable {
    let pages: Int
    var range: String?
}

/// The day a print asks for, `weeks` away from `now`.
func paperPrintDay(weeks: Int, from now: Date = Date()) -> String {
    let calendar = Calendar(identifier: .gregorian)
    let format = DateFormatter()
    format.calendar = calendar
    format.locale = Locale(identifier: "en_US_POSIX")
    format.dateFormat = "yyyy-MM-dd"
    return format.string(from: calendar.date(byAdding: .day, value: 7 * weeks, to: now) ?? now)
}

/// What the week's print holds between its sheet and its footer.
@MainActor
@Observable
private final class PaperPrint {
    var week = 0
    var range = ""
    var who = ""
    var attendance = true
    var memorise = false
    var exercises = false
    var term = false
    var availability = false
    var pages: Int?
    let work = PaperWork()

    var day: String { paperPrintDay(weeks: week) }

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
            MbWeekNavigator(
                days: [], monthNames: nil, showsCurrent: model.week != 0, identifier: "print-week",
                onPrevious: { model.week -= 1 }, onCurrent: { model.week = 0 }, onNext: { model.week += 1 }
            )
            Text(verbatim: model.range).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            HStack(alignment: .top, spacing: Tokens.Space.s2) {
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
                MbCheckbox(label: l10n.t("paper-print-exercises"), isOn: $model.exercises)
                MbCheckbox(label: l10n.t("paper-print-term"), isOn: $model.term)
                MbCheckbox(label: l10n.t("paper-print-availability"), isOn: $model.availability)
            }
        }
        .padding(Tokens.Space.s3)
        .task(id: String(model.week) + model.who + String(model.memorise) + String(model.exercises) + String(model.term) + String(model.availability)) {
            model.pages = nil
            let count = try? await calls.pages(week: model.day, staffIds: model.staff, memorise: model.memorise, exercises: model.exercises, term: model.term, availability: model.availability)
            model.pages = count?.pages
            model.range = count?.range ?? model.range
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
                    controller.printingItem = try await calls.pdf(week: model.day, staffIds: model.staff, memorise: model.memorise, exercises: model.exercises, term: model.term, availability: model.availability)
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

private enum PileStep { case camera, queue, review, sent }

/// «استلام الأوراق»: check in the returned pile, read full pages in one go, and confirm sequentially (060 US5, FR-019, FR-020).
private struct PaperCheckInView: View {
    let calls: PaperCalls

    @State private var work = PaperWork()
    @State private var pile: [PaperSheetRow] = []
    @State private var last: PaperSheetRow?
    @State private var warnings: [String] = []
    @State private var pileQueue = PileQueue()
    @State private var entriesById: [String: PaperEntry] = [:]
    @State private var checkedCodes: Set<String> = []
    @State private var resolvedByCode: [String: PaperResolved] = [:]
    @State private var steadiness = SteadinessTracker()
    @State private var layoutSpec: LayoutSpec? = LayoutSpec.loadBundled()
    @State private var step: PileStep = .camera
    @State private var activeSheetId: String?
    @State private var lastSavedSheet: PaperSheetRow?
    @State private var rescanSheetId: String?
    @State private var cornersNorm: [Point2D] = []
    @State private var lastReadBanner: String?
    @State private var resolving = false
    @State private var analyzing = false
    @Environment(\.dismiss) private var dismiss
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        Group {
            switch step {
            case .queue:
                PileQueueView(
                    items: pileQueue.queueDisplayItems,
                    onSelect: { activeSheetId = $0.sheet.id; step = .review },
                    onStart: { if let next = pileQueue.nextUnconfirmed() { activeSheetId = next.sheet.id; step = .review } },
                    onDone: { clearQueue(); dismiss() },
                    onBack: { step = .camera }
                )
            case .review:
                if let sheetId = activeSheetId, let queued = pileQueue.find(sheetId),
                   let entry = entriesById[sheetId], let reading = queued.reading {
                    AttendancePhotoReviewView(
                        calls: calls,
                        entry: entry,
                        reading: reading,
                        onUpdateReading: { updated in
                            let initialDay = ReadingRules.pickInitialDayIndex(sessions: entry.reviewSessions, reading: updated)
                            let pending = ReadingRules.buildDayReview(
                                sessions: entry.reviewSessions, students: entry.reviewPupils,
                                reading: updated, dayIndex: initialDay, joinedMarks: [:]
                            )?.remaining ?? 0
                            let handwriting = updated.pages.values.reduce(0) { $0 + $1.handwritingCrops.count }
                            pileQueue.updateReading(sheetId: entry.sheet.id, reading: updated, pendingCount: pending, handwritingCount: handwriting)
                        },
                        onRescanUnread: {
                            rescanSheetId = entry.sheet.id
                            step = .camera
                            cornersNorm = []
                            steadiness.reset()
                        },
                        onSaved: { _ in
                            pileQueue.markSaved(entry.sheet.id)
                            entriesById.removeValue(forKey: entry.sheet.id)
                            lastSavedSheet = entry.sheet
                            step = .sent
                        },
                        onBack: { step = .queue }
                    )
                } else {
                    PileQueueView(
                        items: pileQueue.queueDisplayItems,
                        onSelect: { activeSheetId = $0.sheet.id; step = .review },
                        onStart: { if let next = pileQueue.nextUnconfirmed() { activeSheetId = next.sheet.id; step = .review } },
                        onDone: { clearQueue(); dismiss() },
                        onBack: { step = .camera }
                    )
                }
            case .sent:
                if let saved = lastSavedSheet {
                    let next = pileQueue.nextUnconfirmed(afterSheetId: saved.id)
                    PileSentView(
                        savedSheet: saved,
                        nextItem: next,
                        onNext: {
                            if let next {
                                activeSheetId = next.sheet.id
                                step = .review
                            } else {
                                clearQueue()
                                dismiss()
                            }
                        },
                        onDone: { clearQueue(); dismiss() }
                    )
                } else {
                    cameraBody
                }
            case .camera:
                cameraBody
            }
        }
        .onChange(of: scenePhase) { _, phase in
            if phase != .active { clearQueue() }
        }
        .onDisappear { clearQueue() }
    }

    private var cameraBody: some View {
        let readableCount = pileQueue.readableItems.count
        return ScrollView {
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
            PaperFoot {
                if readableCount > 0 {
                    HStack(spacing: Tokens.Space.s2) {
                        MbButton(l10n.t("paper-done"), variant: .secondary, size: .wide) { clearQueue(); dismiss() }
                        MbButton(digits.format(l10n.t("paper-photo-pile-confirm-count", readableCount)), icon: "clipboard-check", size: .wide) {
                            step = .queue
                        }
                    }
                } else {
                    MbButton(l10n.t("paper-done"), size: .wide) { clearQueue(); dismiss() }
                }
            }
        }
        .navigationTitle(l10n.t("paper-check-in"))
        .navigationBarTitleDisplayMode(.inline)
        .task { work.run(l10n.t("paper-error-register")) { try await load() } }
    }

    private var camera: some View {
        ZStack(alignment: .bottom) {
            Color.black.opacity(0.88)
            CameraScanner(
                active: scenePhase == .active && step == .camera, front: false,
                onCode: { code in
                    guard isSheetCode(code), !checkedCodes.contains(code) else { return }
                    work.run(l10n.t("paper-error-unknown")) {
                        let done = try await calls.checkIn(code)
                        checkedCodes.insert(code)
                        last = done.sheet
                        warnings = done.warnings
                        lastReadBanner = nil
                        if pileQueue.find(done.sheet.id) == nil {
                            pileQueue.addOrUpdate(QueuedSheetReading(sheet: done.sheet, reading: nil, pendingCount: 0, handwritingCount: 0, state: .ready))
                        }
                        try await load()
                    }
                },
                onProblem: { _ in },
                onSwitchable: { _ in },
                onSheetFrame: layoutSpec != nil ? { code, qrCorners, frame in
                    handlePileFrame(code: code, qrCorners: qrCorners, frame: frame)
                } : nil
            )
            if !cornersNorm.isEmpty { CornerDotsOverlay(cornersNormalized: cornersNorm) }
            if let statusText = lastReadBanner ?? last.map({ l10n.t("paper-scanned-back", $0.name) }) {
                HStack(spacing: Tokens.Space.s1) {
                    MbIconImage(name: "circle-check", size: 18, color: .white)
                    Text(verbatim: statusText).mbText(theme.type.small).foregroundStyle(.white)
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
                            pileQueue.remove(last.id)
                            entriesById.removeValue(forKey: last.id)
                            resolvedByCode = resolvedByCode.filter { $0.value.sheet?.id != last.id }
                            checkedCodes.removeAll()
                            self.last = nil
                            lastReadBanner = nil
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
                let queued = pileQueue.find(sheet.id)
                MbListRow(
                    primary: sheet.name, secondary: sheet.teacher, showDivider: sheet.id != rows.last?.id, dataRow: true,
                    leading: { EmptyView() },
                    trailing: {
                        if let queued, queued.reading != nil || queued.state == .saved {
                            QueuedSheetChip(item: queued)
                        } else if sheet.state == "returned" {
                            MbStatusChip(kind: .present, label: l10n.t("paper-chip-back"))
                        } else {
                            MbStatusChip(kind: .absent, label: l10n.t("paper-state-not-returned"), icon: "triangle-alert")
                        }
                    }
                )
            }
        }
    }

    private func handlePileFrame(code: String, qrCorners: [Point2D], frame: LumaFrame) {
        guard let spec = layoutSpec, !resolving, !analyzing, step == .camera else { return }
        guard let cached = resolvedByCode[code] else {
            resolving = true
            Task {
                defer { resolving = false }
                if !checkedCodes.contains(code), let done = try? await calls.checkIn(code) {
                    checkedCodes.insert(code)
                    last = done.sheet
                    warnings = done.warnings
                    lastReadBanner = nil
                    if pileQueue.find(done.sheet.id) == nil {
                        pileQueue.addOrUpdate(QueuedSheetReading(sheet: done.sheet, reading: nil, pendingCount: 0, handwritingCount: 0, state: .ready))
                    }
                    try? await load()
                }
                if let res = try? await calls.resolveFull(code, includeEntry: true) {
                    resolvedByCode[code] = res
                    if let s = res.sheet, let e = res.entry { entriesById[s.id] = e }
                }
                steadiness.reset()
            }
            return
        }
        guard let sheet = cached.sheet, let entry = cached.entry,
              (sheet.kind ?? "attendance") == "attendance",
              (sheet.layout ?? 1) <= SUPPORTED_MAX_LAYOUT,
              sheet.state != "replaced"
        else { return }
        let pageNo = cached.page ?? 1
        let existing = pileQueue.find(sheet.id)?.reading
        let isRescan = rescanSheetId == sheet.id
        if !isRescan, existing?.pages[pageNo] != nil { return }

        analyzing = true
        let started = ProcessInfo.processInfo.systemUptime
        let pageSize = entry.page_size ?? 20
        let pageOffset = (pageNo - 1) * pageSize
        let totalPrinted = (entry.printed_students?.isEmpty == false) ? entry.printed_students!.count : entry.students.count
        let pagePupils = max(1, min(pageSize, totalPrinted - pageOffset))
        let outcome = SheetReader.readAttendance(
            frame: frame, qrCorners: qrCorners, spec: spec,
            dayCount: max(1, min(7, entry.sessions.count)),
            pupilCount: pagePupils,
            pageNumber: pageNo,
            printedStudents: entry.printed_students ?? [],
            sessionIds: entry.sessions.map(\.id)
        )
        let elapsedMs = Int64((ProcessInfo.processInfo.systemUptime - started) * 1000)
        analyzing = false
        switch outcome {
        case .failure:
            cornersNorm = []
        case .success(let page, let corners):
            cornersNorm = corners
            guard steadiness.isSteady(corners640: corners.map { Point2D(x: $0.x * 640, y: $0.y * 640) }, frameDurationMs: elapsedMs),
                  !page.exceedsDoubtCutoff
            else { return }
            let nextPage: PageReading
            if isRescan, let prior = existing?.pages[pageNo] {
                nextPage = ReadingRules.mergeRescan(existing: prior, fresh: page)
            } else {
                nextPage = page
            }
            var updatedReading = existing ?? SheetReading(
                sheetId: sheet.id, number: sheet.number, kind: sheet.kind ?? "attendance",
                layout: sheet.layout ?? 1, totalPages: sheet.pages ?? 1, pages: [:],
                createdAtMs: Int64(Date().timeIntervalSince1970 * 1000)
            )
            updatedReading.pages[pageNo] = nextPage
            let initialDay = ReadingRules.pickInitialDayIndex(sessions: entry.reviewSessions, reading: updatedReading)
            let pending = ReadingRules.buildDayReview(
                sessions: entry.reviewSessions, students: entry.reviewPupils,
                reading: updatedReading, dayIndex: initialDay, joinedMarks: [:]
            )?.remaining ?? 0
            let handwriting = updatedReading.pages.values.reduce(0) { $0 + $1.handwritingCrops.count }
            pileQueue.addOrUpdate(QueuedSheetReading(
                sheet: sheet, reading: updatedReading, pendingCount: pending,
                handwritingCount: handwriting, state: pileQueue.stateFor(pendingCount: pending, handwritingCount: handwriting)
            ))
            last = sheet
            lastReadBanner = l10n.t("paper-photo-pile-next")
            if isRescan {
                rescanSheetId = nil
                activeSheetId = sheet.id
                step = .review
            }
        }
    }

    private func clearQueue() {
        pileQueue.clear()
        entriesById.removeAll()
        checkedCodes.removeAll()
        resolvedByCode.removeAll()
        steadiness.reset()
        cornersNorm = []
        lastReadBanner = nil
        activeSheetId = nil
        lastSavedSheet = nil
        rescanSheetId = nil
        step = .camera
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
        case "exercises", "term", "availability": PaperExtrasView(calls: calls, sheetId: sheetId)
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
