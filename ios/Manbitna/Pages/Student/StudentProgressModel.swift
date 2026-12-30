import Foundation
import Observation
import Progress029

/// 029 FR-031: the pupil's progress as the school words it (labels, values, dates and passage titles are shown
/// as sent; nothing here formats or recomputes them).
typealias ProgressWire = Progress029.Components.Schemas

enum ProgressTab: String, CaseIterable, Sendable {
    case report, absence, memorization, repetition

    var isMap: Bool { self == .memorization || self == .repetition }
}

enum ProgressPeriod: String, CaseIterable, Sendable {
    case month, term, year
}

/// The 029 calls for one membership: a pupil's reads, and what an assigned teacher records.
struct StudentProgressService: Sendable {
    let client: Progress029.Client
    let membershipId: String

    private func call<T: Sendable>(_ body: @Sendable () async throws -> T) async throws(StudentFailure) -> T {
        do { return try await body() } catch { throw StudentFailure(error) }
    }

    func report(_ studentId: String, period: ProgressPeriod, on: String?) async throws(StudentFailure) -> ProgressWire.Report {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.getProgressReport(
                path: .init(membershipId: id, studentId: studentId),
                query: .init(period: .init(rawValue: period.rawValue), on: on)
            ).ok.body.json
        }
    }

    func absences(_ studentId: String, period: ProgressPeriod, on: String?) async throws(StudentFailure) -> ProgressWire.Absences {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.getProgressAbsences(
                path: .init(membershipId: id, studentId: studentId),
                query: .init(period: .init(rawValue: period.rawValue), on: on)
            ).ok.body.json
        }
    }

    func memorization(_ studentId: String, hizb: Int?, period: ProgressPeriod, on: String?) async throws(StudentFailure) -> ProgressWire.Map {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.getMemorizationMap(
                path: .init(membershipId: id, studentId: studentId),
                query: .init(hizb: hizb, period: .init(rawValue: period.rawValue), on: on)
            ).ok.body.json
        }
    }

    func repetition(_ studentId: String, hizb: Int?, period: ProgressPeriod, on: String?) async throws(StudentFailure) -> ProgressWire.Map {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.getRepetitionMap(
                path: .init(membershipId: id, studentId: studentId),
                query: .init(hizb: hizb, period: .init(rawValue: period.rawValue), on: on)
            ).ok.body.json
        }
    }

    /// The A4 PDF the web opens (045); the iPhone shows it in Quick Look.
    func printDocument(_ studentId: String, period: ProgressPeriod, on: String?) async throws(StudentFailure) -> Data {
        let (client, id) = (client, membershipId)
        return try await call {
            let body = try await client.printProgressReport(
                path: .init(membershipId: id, studentId: studentId),
                query: .init(period: .init(rawValue: period.rawValue), on: on)
            ).ok.body.pdf
            return try await Data(collecting: body, upTo: 16 << 20)
        }
    }

    // MARK: Recording (FR-032 to FR-036). Every id is made here: sending it again answers as the first time.

    func recitation(_ groupId: String, date: String?) async throws(StudentFailure) -> ProgressWire.RecitationSheet {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.getRecitationSheet(path: .init(membershipId: id, groupId: groupId), query: .init(date: date)).ok.body.json
        }
    }

    /// One unit for the group's pupils who have none (061 FR-032). `size` counts verses only.
    func setGroupUnit(_ groupId: String, unit: String, size: Int?) async throws(StudentFailure) {
        let (client, id) = (client, membershipId)
        guard let unit = ProgressWire.GroupUnit.UnitPayload(rawValue: unit) else { return }
        _ = try await call {
            try await client.setGroupLearningUnit(path: .init(membershipId: id, groupId: groupId), body: .json(.init(unit: unit, size: size))).ok
        }
    }

    /// Around `passage`, or around the one to propose.
    func passages(_ studentId: String, passage: String?) async throws(StudentFailure) -> ProgressWire.PassageOptions {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.getPassageOptions(path: .init(membershipId: id, studentId: studentId), query: .init(passage: passage)).ok.body.json
        }
    }

    func record(_ studentId: String, lessonId: String, _ lesson: ProgressWire.LessonInput) async throws(StudentFailure) {
        let (client, id) = (client, membershipId)
        try await call {
            let answer = try await client.recordLesson(path: .init(membershipId: id, studentId: studentId, lessonId: lessonId), body: .json(lesson))
            // 200 says it was already there with the same content.
            if case .created = answer { return }
            _ = try answer.ok
        }
    }

    func correct(_ studentId: String, lessonId: String, id correction: String, reason: String, _ l: ProgressWire.LessonInput) async throws(StudentFailure) {
        let (client, id) = (client, membershipId)
        _ = try await call {
            try await client.correctLesson(
                path: .init(membershipId: id, studentId: studentId, lessonId: lessonId),
                body: .json(.init(
                    id: correction, reason: reason, date: l.date, kind: l.kind, passage: l.passage, page: l.page, surah: l.surah,
                    from: l.from, to: l.to, mark: l.mark, errors: l.errors, prompts: l.prompts, target: l.target
                ))
            ).ok
        }
    }

    func void(_ studentId: String, lessonId: String, id change: String, reason: String) async throws(StudentFailure) {
        let (client, id) = (client, membershipId)
        _ = try await call {
            try await client.voidLesson(
                path: .init(membershipId: id, studentId: studentId, lessonId: lessonId), body: .json(.init(id: change, reason: reason))
            ).ok
        }
    }

    func practise(_ studentId: String, lessonId: String, id change: String, count: Int, date: String, reason: String) async throws(StudentFailure) {
        let (client, id) = (client, membershipId)
        _ = try await call {
            try await client.addPractice(
                path: .init(membershipId: id, studentId: studentId, lessonId: lessonId),
                body: .json(.init(id: change, count: count, date: date, reason: reason))
            ).ok
        }
    }
}

/// One screen's state. The period and the selected hizb live here, so a pull to refresh, a period change and a
/// tap on a juz all go through `load`. Only the latest request may write its answer.
@MainActor @Observable
final class StudentProgressModel {
    let studentId: String
    let service: StudentProgressService
    private let onFailure: (StudentFailure) -> Void

    /// The sheet the teacher records in; nil when closed.
    var task: RecordTask?
    /// Rises when something was recorded: the list of lessons reads again.
    private(set) var recorded = 0
    private(set) var tab: ProgressTab = .report
    private(set) var period: ProgressPeriod = .month
    /// A date inside the period shown; nil is the school's current one.
    private(set) var on: String?
    private(set) var report: ProgressWire.Report?
    private(set) var absences: ProgressWire.Absences?
    private(set) var memorization: ProgressWire.Map?
    private(set) var repetition: ProgressWire.Map?
    private(set) var failure: StudentFailure?
    private(set) var loading = false
    private(set) var printing = false
    var document: URL? { didSet { PrintedPDF.discard(oldValue) } }
    /// The link receives no attendance: the school refused the absences (403), so the tab goes.
    private(set) var attendanceRefused = false
    private var hizb: [ProgressTab: Int] = [:]
    private var generation = 0
    /// The period changed since the report was read: the header's results are of the old one.
    private var reportStale = false

    init(studentId: String, service: StudentProgressService, onFailure: @escaping (StudentFailure) -> Void) {
        self.studentId = studentId
        self.service = service
        self.onFailure = onFailure
    }

    var attendance: Bool { !attendanceRefused && (report?.attendance ?? true) }

    /// The tabs of the segmented control; no absences without attendance.
    var tabs: [ProgressTab] { attendance ? ProgressTab.allCases : [.report, .memorization, .repetition] }

    var studentName: String? { report?.student.name ?? absences?.student.name ?? memorization?.student.name ?? repetition?.student.name }

    /// The map on screen, when the tab is one.
    var map: ProgressWire.Map? {
        switch tab {
        case .memorization: memorization
        case .repetition: repetition
        default: nil
        }
    }

    /// The period of the tab on screen, as the school labels it.
    var shownPeriod: ProgressWire.Period? {
        switch tab {
        case .report: report?.period
        case .absence: absences?.period
        case .memorization: memorization?.period
        case .repetition: repetition?.period
        }
    }

    /// The period the header and its arrows speak of: the report's, which every tab's header needs.
    var periodShown: ProgressWire.Period? { report?.period ?? shownPeriod }

    var hasContent: Bool {
        switch tab {
        case .report: report != nil
        case .absence: absences != nil
        case .memorization: memorization != nil
        case .repetition: repetition != nil
        }
    }

    func select(_ next: ProgressTab) async {
        guard tab != next else { return }
        tab = next
        failure = nil
        if !hasContent || (next == .report && reportStale) { await load() }
    }

    func setPeriod(_ next: ProgressPeriod) async {
        guard period != next else { return }
        period = next
        await reloadAll()
    }

    /// The previous or next period (`earlierOn`, `laterOn`).
    func open(on date: String) async {
        on = date
        await reloadAll()
    }

    /// A juz or a passage of the map: the hizb to show.
    func jump(toHizb value: Int) async {
        guard tab.isMap else { return }
        hizb[tab] = value
        await load()
    }

    /// A new period makes the other tabs stale; only the one on screen is fetched now. The memorization map
    /// covers the whole history, so it keeps its answer.
    private func reloadAll() async {
        reportStale = true
        absences = nil
        repetition = nil
        await load()
    }

    /// What was recorded changes every tab.
    func readAgain() async {
        recorded += 1
        memorization = tab == .memorization ? memorization : nil
        repetition = tab == .repetition ? repetition : nil
        reportStale = true
        await load()
    }

    func load() async {
        generation += 1
        let token = generation
        let (current, kind, date) = (tab, period, on)
        loading = true
        failure = nil
        defer { if token == generation { loading = false } }
        do {
            // Every tab has the report's results in its header.
            if current == .report || report == nil || reportStale {
                let value = try await service.report(studentId, period: kind, on: date)
                guard token == generation else { return }
                report = value
                reportStale = false
            }
            switch current {
            case .report: break
            case .absence:
                let value = try await service.absences(studentId, period: kind, on: date)
                guard token == generation else { return }
                absences = value
            case .memorization:
                let value = try await service.memorization(studentId, hizb: hizb[current], period: kind, on: date)
                guard token == generation else { return }
                memorization = value
                hizb[current] = value.hizb
            case .repetition:
                let value = try await service.repetition(studentId, hizb: hizb[current], period: kind, on: date)
                guard token == generation else { return }
                repetition = value
                hizb[current] = value.hizb
            }
        } catch {
            guard token == generation, !error.cancelled else { return }
            if current == .absence, error.problem?.status == 403 {
                attendanceRefused = true
                tab = .report
                if report == nil { await load() }
                return
            }
            failure = error
            onFailure(error)
        }
    }

    /// Fetches the report and opens it in Quick Look; the file is deleted when the preview closes.
    func printReport(jobName: String) async {
        guard !printing else { return }
        printing = true
        defer { printing = false }
        do {
            let pdf = try await service.printDocument(studentId, period: period, on: on)
            document = try PrintedPDF.write(pdf, name: jobName)
        } catch let error as StudentFailure {
            guard !error.cancelled else { return }
            failure = error
            onFailure(error)
        } catch {
            // The temporary file could not be written (a full phone): the button stays usable.
        }
    }
}
