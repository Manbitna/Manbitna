import Changes066
import Foundation
import Observation

/// The generated types of the 066 contract: the school decides what fits and writes every sentence.
typealias LessonWire = Changes066.Components.Schemas

/// What «الجدول» shows: the whole school, or one group, teacher or room.
enum LessonSubject: Equatable, Hashable, Sendable {
    case school
    case group(String)
    case teacher(String)
    case room(String)

    var kind: String {
        switch self {
        case .school: "school"
        case .group: "group"
        case .teacher: "teacher"
        case .room: "room"
        }
    }

    var subjectId: String? {
        switch self {
        case .school: nil
        case .group(let id), .teacher(let id), .room(let id): id
        }
    }

    /// The id of the picker's option, `kind:id`.
    var optionId: String { subjectId.map { "\(kind):\($0)" } ?? kind }

    init(optionId: String) {
        let parts = optionId.split(separator: ":", maxSplits: 1).map(String.init)
        self = switch (parts.first, parts.count > 1 ? parts[1] : nil) {
        case ("group", let id?): .group(id)
        case ("teacher", let id?): .teacher(id)
        case ("room", let id?): .room(id)
        default: .school
        }
    }
}

/// 067 additive day metadata merged with 066 `Week.days`.
struct TimetableDay: Equatable, Sendable, Decodable {
    var date: String
    var name: String
    var off: String?
    var lessonCount: Int?
}

/// 067 additive week model wrapping the generated 066 `Week` with `scopeLocked` and per-day `lessonCount`.
struct TimetableWeek: Equatable, Sendable {
    var wire: LessonWire.Week
    var scopeLocked: String?
    var dayCounts: [String: Int]

    var from: String { wire.from }
    var openDay: String? { wire.openDay }
    var hours: [LessonWire.Hours] { wire.hours }
    var lessons: [LessonWire.Lesson] { wire.lessons }
    var movedAway: [LessonWire.Lesson] { wire.movedAway }
    var preparing: Bool { wire.preparing }
    var isScopeLockedWeekly: Bool { scopeLocked == "weekly" }
    var days: [TimetableDay] {
        wire.days.map { TimetableDay(date: $0.date, name: $0.name, off: $0.off, lessonCount: dayCounts[$0.date]) }
    }

    init(wire: LessonWire.Week, scopeLocked: String? = nil, dayCounts: [String: Int] = [:]) {
        self.wire = wire
        self.scopeLocked = scopeLocked
        self.dayCounts = dayCounts
    }

    private struct Meta: Decodable {
        var scopeLocked: String?
        var days: [DayMeta]?
        struct DayMeta: Decodable {
            var date: String
            var lessonCount: Int?
        }
    }

    /// Decodes a 066/067 `GET /timetable/week` payload, tolerating absent `scopeLocked` / `lessonCount` for backwards compatibility.
    static func decode(data: Data) throws -> TimetableWeek {
        let decoder = JSONDecoder()
        let wire = try decoder.decode(LessonWire.Week.self, from: data)
        let meta = try? decoder.decode(Meta.self, from: data)
        var counts: [String: Int] = [:]
        for day in meta?.days ?? [] {
            if let count = day.lessonCount { counts[day.date] = count }
        }
        return TimetableWeek(wire: wire, scopeLocked: meta?.scopeLocked, dayCounts: counts)
    }
}

/// 066: the week the office can change (Android `LessonChangeViewModel`).
protocol LessonChangeService: Sendable {
    /// The week that holds `date`; the current one without it.
    func week(_ date: String?, subject: LessonSubject) async throws -> LessonWire.Week
    /// 067: the week or recurring regular timetable (`regular = true`) with per-day `lessonCount` and `scopeLocked`.
    func week(_ date: String?, subject: LessonSubject, regular: Bool) async throws -> TimetableWeek
    func options(sessionId: String, week: String) async throws -> LessonWire.Options
    func preview(_ request: LessonWire.ChangeRequest) async throws -> LessonWire.Preview
    func preview(_ request: LessonWire.ChangeRequest, regular: Bool) async throws -> LessonWire.Preview
    func apply(_ request: LessonWire.ConfirmRequest) async throws -> LessonWire.Change
    func apply(_ request: LessonWire.ConfirmRequest, regular: Bool) async throws -> LessonWire.Change
    func recentChanges() async throws -> [LessonWire.Change]
    func undo(changeId: String, clientId: String) async throws -> LessonWire.Change
    func groupChoices() async throws -> [Sched.Ref]
    func slotChoices() async throws -> SlotChoices
}

extension LessonChangeService {
    func week(_ date: String?, subject: LessonSubject, regular: Bool) async throws -> TimetableWeek {
        TimetableWeek(wire: try await week(date, subject: subject), scopeLocked: regular ? "weekly" : nil)
    }

    func preview(_ request: LessonWire.ChangeRequest, regular: Bool) async throws -> LessonWire.Preview {
        try await preview(request)
    }

    func apply(_ request: LessonWire.ConfirmRequest, regular: Bool) async throws -> LessonWire.Change {
        try await apply(request)
    }
}

extension LiveSchedulingService: LessonChangeService {
    private static func jsonWithRegular(_ value: some Encodable) throws -> Data {
        let encoded = try JSONEncoder().encode(value)
        guard var object = try JSONSerialization.jsonObject(with: encoded) as? [String: Any] else {
            throw APIError.transport(.unrecognized)
        }
        object["regular"] = true
        return try JSONSerialization.data(withJSONObject: object)
    }

    private static var changeDecoder: JSONDecoder {
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .custom { decoder in
            let container = try decoder.singleValueContainer()
            return try LenientISO8601().decode(try container.decode(String.self))
        }
        return decoder
    }

    func week(_ date: String?, subject: LessonSubject) async throws -> LessonWire.Week {
        try await lessonChanges.getTimetableWeek(
            path: .init(membershipId: membershipId),
            query: .init(week: date, subject: .init(rawValue: subject.kind), subjectId: subject.subjectId)
        ).ok.body.json
    }

    func week(_ date: String?, subject: LessonSubject, regular: Bool) async throws -> TimetableWeek {
        var components = URLComponents()
        components.path = "/m/\(membershipId)/timetable/week"
        var items: [URLQueryItem] = [URLQueryItem(name: "subject", value: subject.kind)]
        if !regular, let date { items.append(URLQueryItem(name: "week", value: date)) }
        if let subjectId = subject.subjectId { items.append(URLQueryItem(name: "subjectId", value: subjectId)) }
        if regular { items.append(URLQueryItem(name: "regular", value: "true")) }
        components.queryItems = items
        guard let path = components.string else { throw APIError.transport(.unrecognized) }
        let data = try await api.queueData(.get, path: path, json: nil)
        return try TimetableWeek.decode(data: data)
    }

    func options(sessionId: String, week: String) async throws -> LessonWire.Options {
        try await lessonChanges.getLessonOptions(
            path: .init(membershipId: membershipId, sessionId: sessionId), query: .init(week: week)
        ).ok.body.json
    }

    func preview(_ request: LessonWire.ChangeRequest) async throws -> LessonWire.Preview {
        try await lessonChanges.previewTimetableChange(
            path: .init(membershipId: membershipId), body: .json(request)
        ).ok.body.json
    }

    func preview(_ request: LessonWire.ChangeRequest, regular: Bool) async throws -> LessonWire.Preview {
        guard regular else { return try await preview(request) }
        let data = try await api.sendJSON(
            .post, path: "/m/\(membershipId)/timetable/changes/preview",
            json: try Self.jsonWithRegular(request), operation: "previewTimetableChange"
        )
        return try JSONDecoder().decode(LessonWire.Preview.self, from: data)
    }

    func apply(_ request: LessonWire.ConfirmRequest) async throws -> LessonWire.Change {
        let output = try await lessonChanges.applyTimetableChange(path: .init(membershipId: membershipId), body: .json(request))
        // 200: this `clientId` was already applied, when the first answer was lost.
        if case .ok(let done) = output { return try done.body.json }
        return try output.created.body.json
    }

    func apply(_ request: LessonWire.ConfirmRequest, regular: Bool) async throws -> LessonWire.Change {
        guard regular else { return try await apply(request) }
        let data = try await api.sendJSON(
            .post, path: "/m/\(membershipId)/timetable/changes",
            json: try Self.jsonWithRegular(request), operation: "applyTimetableChange"
        )
        return try Self.changeDecoder.decode(LessonWire.Change.self, from: data)
    }

    // shortcut: the first page only; page with `nextCursor` when a school outgrows it.
    func recentChanges() async throws -> [LessonWire.Change] {
        try await lessonChanges.listTimetableChanges(path: .init(membershipId: membershipId)).ok.body.json.items
    }

    func undo(changeId: String, clientId: String) async throws -> LessonWire.Change {
        try await lessonChanges.undoTimetableChange(
            path: .init(membershipId: membershipId, changeId: changeId), body: .json(.init(clientId: clientId))
        ).created.body.json
    }
}

/// The phone's way to change a lesson (066 stories 1, 2 and 6): a day at a time, four choices, a list of the times that
/// fit, one confirmation. The model only sends and shows what the school answers; it decides nothing about what fits.
@Observable @MainActor
final class LessonChangeModel {
    enum Step: Equatable { case menu, times, teachers, rooms, typed, confirm }
    enum Scope: String { case once, weekly }
    enum Toast: Equatable {
        /// The change to undo.
        case done(String)
        /// A lesson added; the change to undo, none for an extra session.
        case added(String?)
        case undone
    }

    private(set) var timetableWeek: TimetableWeek?
    var week: LessonWire.Week? { timetableWeek?.wire }
    /// True when editing the recurring regular timetable (`regular=true` or server `scopeLocked == "weekly"`).
    let regular: Bool
    var scopeLocked: Bool { regular || timetableWeek?.isScopeLockedWeekly == true }
    private(set) var recent: [LessonWire.Change] = []
    private(set) var groups: [Sched.Ref] = []
    private(set) var choices = SlotChoices()
    private(set) var subject = LessonSubject.school
    /// The day on screen, ISO; nil until the first week arrived.
    private(set) var selectedDay: String?
    /// A failure of the page.
    var failure: APIError?

    private(set) var step: Step?
    private(set) var lesson: LessonWire.Lesson?
    private(set) var options: LessonWire.Options?
    private(set) var preview: LessonWire.Preview?
    private(set) var request: LessonWire.ChangeRequest?
    /// The teacher chosen: the preview's places do not carry one.
    private(set) var newTeacher: String?
    var scope = Scope.once
    var notifyFamilies = true
    var replaceSingleChanges = false
    var query = ""
    var typedDate = ""
    var typedStart = ""
    var typedEnd = ""
    private(set) var busy = false
    /// A failure of the sheet.
    private(set) var sheetFailure: APIError?
    /// The confirmation did not reach the school: the same request can be sent again.
    private(set) var notSaved = false
    var toast: Toast?

    /// One per confirmation shown, so that trying again never applies a change twice.
    private var clientId = ""
    private var undoIds: [String: String] = [:]
    private let service: any LessonChangeService
    private let today: String

    /// The new lesson a search result asked for (066 FR-043), taken once by the page.
    private var asked: [String: String]?

    init(service: any LessonChangeService, today: String, query: [String: String] = [:], regular: Bool = false) {
        self.service = service
        self.today = today
        let regularQuery = query["regular"]
        self.regular = regular || regularQuery == "1" || regularQuery == "true"
        for kind in ["group", "teacher", "room"] {
            if let id = query[kind] { subject = LessonSubject(optionId: "\(kind):\(id)") }
        }
        selectedDay = self.regular ? nil : query["date"]
        asked = query["once"] == nil ? nil : query
        if self.regular { scope = .weekly }
    }

    // MARK: The week

    /// The day shown: the one picked while the week holds it, else the one the school opens, else today, else the first.
    var day: String? {
        guard let week else { return selectedDay }
        let dates = week.days.map(\.date)
        return [selectedDay, week.openDay, today].compactMap { $0 }.first { dates.contains($0) } ?? dates.first
    }

    var lessons: [LessonWire.Lesson] { onDay(week?.lessons ?? []) { $0.date } }
    /// Lessons that left this day for another.
    var movedAway: [LessonWire.Lesson] { onDay(week?.movedAway ?? []) { $0.movedFrom ?? $0.date } }

    /// Lesson count for a day strip cell: prefers server `lessonCount`, falling back to counting lessons on that date.
    func dayLessonCount(_ item: TimetableDay) -> Int {
        if let count = item.lessonCount { return count }
        return (week?.lessons ?? []).filter { $0.date == item.date && (regular || $0.status != .cancelled) }.count
    }

    var dayCountsByDate: [String: Int] {
        guard let timetableWeek else { return [:] }
        return Dictionary(uniqueKeysWithValues: timetableWeek.days.map { ($0.date, dayLessonCount($0)) })
    }

    private func onDay(_ all: [LessonWire.Lesson], _ date: (LessonWire.Lesson) -> String) -> [LessonWire.Lesson] {
        guard let day else { return [] }
        return all.filter { date($0) == day }.sorted { ($0.start, $0.group.name) < ($1.start, $1.group.name) }
    }

    /// What changes when the page must be read again.
    var weekKey: String { regular ? "regular/\(subject.optionId)" : "\(selectedDay ?? "")/\(subject.optionId)" }

    func load() async {
        let date = regular ? nil : selectedDay, subject = subject, regular = regular
        failure = nil
        do {
            let loaded = try await service.week(date, subject: subject, regular: regular)
            guard !Task.isCancelled, subject == self.subject else { return }
            timetableWeek = loaded
            if loaded.isScopeLockedWeekly { scope = .weekly }
            selectedDay = day
        } catch {
            if !Task.isCancelled { failure = APIError.from(error) }
            return
        }
        // Beside the week: a refusal of one of these leaves its part out.
        recent = (try? await service.recentChanges()) ?? recent
        if groups.isEmpty { groups = (try? await service.groupChoices()) ?? [] }
        if choices == SlotChoices() { choices = (try? await service.slotChoices()) ?? SlotChoices() }
    }

    func selectDay(_ date: String) { selectedDay = date }

    /// The same weekday, `weeks` away.
    func shift(weeks: Int) {
        guard let day else { return }
        selectedDay = SchedDates.addingDays(7 * weeks, to: day) ?? day
    }

    func select(_ subject: LessonSubject) { self.subject = subject }

    // MARK: Adding

    /// The form of «+», filled in with what the timetable shows.
    func askedLesson(extra: any ExtraSessionsService) -> LessonAddModel? {
        guard let asked, let day = asked["date"] ?? day else { return nil }
        self.asked = nil
        return newLesson(extra: extra, day: day, start: asked["start"])
    }

    func newLesson(extra: any ExtraSessionsService, day: String, start: String? = nil) -> LessonAddModel {
        let teacher = choices.teachers.first { $0.id == subject.subjectId }
        return LessonAddModel(
            service: service, extra: extra, day: day, hours: start == nil ? week?.hours.first : nil, subject: subject,
            teacherName: teacher?.name, start: start, regular: regular || scopeLocked
        )
    }

    func added(_ change: String?) async {
        toast = .added(change)
        await load()
    }

    // MARK: Choosing

    func open(_ lesson: LessonWire.Lesson) {
        close()
        self.lesson = lesson
        step = .menu
    }

    func close() {
        step = nil
        options = nil
        preview = nil
        request = nil
        newTeacher = nil
        sheetFailure = nil
        notSaved = false
        query = ""
    }

    func back(to step: Step) {
        self.step = step
        sheetFailure = nil
        notSaved = false
    }

    /// Opens the times, teachers or rooms of the lesson.
    func choose(_ step: Step) async {
        guard let lesson, let week else { return }
        self.step = step
        query = ""
        sheetFailure = nil
        guard options?.lesson.sessionId != lesson.sessionId else { return }
        do {
            options = try await service.options(sessionId: lesson.sessionId, week: week.from)
        } catch {
            if !Task.isCancelled { sheetFailure = APIError.from(error) }
        }
    }

    /// The times that fit by day, the lesson's own day first.
    static func timeDays(_ times: [LessonWire.Place], first: String) -> [(date: String, places: [LessonWire.Place])] {
        Dictionary(grouping: times, by: \.date)
            .sorted { ($0.key == first ? "" : $0.key) < ($1.key == first ? "" : $1.key) }
            .map { ($0.key, $0.value.sorted { $0.start < $1.start }) }
    }

    /// Without hamza, taa marbuta and vowels (FR-014).
    static func fold(_ text: String) -> String {
        // Decomposed, a hamza and a vowel are marks of their own; so is a French accent.
        var bare = String.UnicodeScalarView()
        bare.append(contentsOf: text.lowercased().decomposedStringWithCanonicalMapping.unicodeScalars.filter {
            $0.properties.generalCategory != .nonspacingMark && $0 != "ـ"
        })
        return String(bare).replacingOccurrences(of: "ة", with: "ه").replacingOccurrences(of: "ى", with: "ي")
    }

    /// The choices whose name or subject holds every word typed, grouped in the order of `sections`.
    static func sections(
        _ all: [LessonWire.Choice], query: String, order: [LessonWire.Choice.Value2Payload.SectionPayload]
    ) -> [(section: LessonWire.Choice.Value2Payload.SectionPayload, choices: [LessonWire.Choice])] {
        let words = fold(query).split(separator: " ")
        let found = all.filter { choice in
            let text = fold("\(choice.value1.name) \(choice.value2.subject ?? "")")
            return words.allSatisfy { text.contains($0) }
        }
        return order.compactMap { section in
            let choices = found.filter { $0.value2.section == section }
            return choices.isEmpty ? nil : (section, choices)
        }
    }

    func openTyped() {
        guard let lesson else { return }
        typedDate = lesson.date
        typedStart = lesson.start
        typedEnd = lesson.end
        back(to: .typed)
    }

    var typedValid: Bool { !typedDate.isEmpty && !typedStart.isEmpty && typedStart < typedEnd }

    func pick(_ place: LessonWire.Place) async {
        guard let lesson else { return }
        if let other = place.swapWith {
            await propose(.init(action: .swap, sessionId: lesson.sessionId, withSessionId: other.sessionId))
        } else {
            await propose(.init(
                action: .move, sessionId: lesson.sessionId, date: place.date, start: place.start, end: place.end,
                // The empty room the school proposed, which the list showed (FR-023).
                roomId: place.roomChanged == true ? place.room?.id : nil
            ))
        }
    }

    func pickTyped() async {
        guard let lesson, typedValid else { return }
        await propose(.init(action: .move, sessionId: lesson.sessionId, date: typedDate, start: typedStart, end: typedEnd))
    }

    func pickTeacher(_ choice: LessonWire.Choice) async {
        guard let lesson else { return }
        newTeacher = choice.value1.name
        await propose(.init(action: .teacher, sessionId: lesson.sessionId, teacherId: choice.value1.id))
    }

    func pickRoom(_ choice: LessonWire.Choice) async {
        guard let lesson else { return }
        await propose(.init(action: .room, sessionId: lesson.sessionId, roomId: choice.value1.id))
    }

    func cancelLesson() async {
        guard let lesson else { return }
        await propose(.init(action: .cancel, sessionId: lesson.sessionId))
    }

    // MARK: Confirming

    private func propose(_ request: LessonWire.ChangeRequest) async {
        guard !busy else { return }
        busy = true
        defer { busy = false }
        sheetFailure = nil
        do {
            let preview = try await service.preview(request, regular: regular || scopeLocked)
            // The sheet was closed meanwhile.
            guard step != nil else { return }
            if request.action != .teacher { newTeacher = nil }
            self.request = request
            self.preview = preview
            // «هذه المرة فقط» first unless locked to the recurring weekly timetable (067 FR-020).
            scope = scopeLocked ? .weekly : .once
            notifyFamilies = true
            replaceSingleChanges = false
            notSaved = false
            clientId = UUID().uuidString.lowercased()
            step = .confirm
        } catch {
            if !Task.isCancelled { sheetFailure = APIError.from(error) }
        }
    }

    var scopePreview: LessonWire.ScopePreview? { (scopeLocked || scope == .weekly) ? preview?.weekly : preview?.once }

    /// Cancelling once is 038's own window, with its reasons and its notice.
    var cancelsOnce: Bool { !scopeLocked && request?.action == .cancel && scope == .once }

    var canConfirm: Bool { !busy && (cancelsOnce || scopePreview?.allowed == true) }

    /// Applies the change. The result is the session whose cancellation 038 must confirm, when it is a single one.
    @discardableResult
    func confirm() async -> String? {
        guard let request, let preview, canConfirm else { return nil }
        if cancelsOnce {
            close()
            return request.sessionId
        }
        let effectiveScope: Scope = scopeLocked ? .weekly : scope
        busy = true
        defer { busy = false }
        sheetFailure = nil
        notSaved = false
        do {
            let change = try await service.apply(.init(
                value1: request,
                value2: .init(
                    clientId: clientId, scope: effectiveScope == .once ? .once : .weekly, notifyFamilies: notifyFamilies,
                    singleChanges: replaceSingleChanges ? .replace : .keep,
                    fingerprints: .init(additionalProperties: preview.fingerprints.additionalProperties)
                )
            ), regular: regular || scopeLocked)
            // The day of the changed lesson opens (FR-004).
            if !regular, request.action == .move, let date = request.date { selectedDay = date }
            close()
            toast = .done(change.id)
            await load()
        } catch {
            await refused(APIError.from(error))
        }
        return nil
    }

    private func refused(_ error: APIError) async {
        switch error {
        case .transport:
            notSaved = true
        case .problem(let problem) where problem.code == "lesson_changed":
            // The lesson as it is now, with the reason.
            let id = lesson?.sessionId
            await load()
            if let now = week?.lessons.first(where: { $0.sessionId == id }) { open(now) } else { close() }
            if step == nil { failure = error } else { sheetFailure = error }
        default:
            sheetFailure = error
        }
    }

    // MARK: Undo

    func undo(_ changeId: String) async {
        guard !busy else { return }
        busy = true
        defer { busy = false }
        failure = nil
        let clientId = undoIds[changeId] ?? UUID().uuidString.lowercased()
        undoIds[changeId] = clientId
        do {
            _ = try await service.undo(changeId: changeId, clientId: clientId)
            toast = .undone
            await load()
        } catch {
            let refusal = APIError.from(error)
            await load()
            failure = refusal
        }
    }
}
