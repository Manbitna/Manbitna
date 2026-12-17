import Foundation
import Observation

// State holders of the office attendance pages (feature 017 T069, T070; port of Android `followup/FollowupViewModels.kt`,
// `admin/attendance/AttendanceSettingsScreen.kt` and `schedule/ScheduleViewModel.kt`). One request at a time per
// action; a failure is kept for the page, never thrown to it.

// MARK: - Today (P31)

@Observable @MainActor
final class OfficeTodayModel {
    private(set) var loaded = false
    private(set) var today: OfficeToday?
    private(set) var problem: APIError?

    private let service: any OfficeTodayService

    init(service: any OfficeTodayService) {
        self.service = service
    }

    func load(date: String?) async {
        problem = nil
        defer { loaded = true }
        do throws(APIError) {
            today = try await service.today(date: date)
        } catch {
            problem = error
        }
    }
}

// MARK: - Settings (P35)

/// The four fields as typed. `change()` is what the school is sent, or the messages to show first; the school
/// checks the same bounds again.
struct OfficeSettingsDraft: Equatable, Sendable {
    var releasePolicy: String
    var windowDays: String
    var cutoff: String
    var graceMinutes: String
    var selfCheckIn: Bool
    var arrivalNotifications: Bool
    var leadMinutes: String

    init(_ settings: OfficeAttendanceSettings) {
        releasePolicy = settings.releasePolicy
        windowDays = String(settings.correctionWindowTeachingDays)
        cutoff = settings.dailyCutoffTime
        graceMinutes = String(settings.sessionGraceMinutes)
        selfCheckIn = settings.selfCheckIn
        arrivalNotifications = settings.arrivalNotifications
        leadMinutes = String(settings.checkInLeadMinutes)
    }

    enum Invalid: Equatable, Sendable {
        /// Fluent ids of the field messages.
        case window, grace, lead
    }

    static let windowRange = 0...5
    static let graceRange = 0...240
    static let leadRange = 0...60

    /// People may type Arabic-Indic digits.
    static func number(_ text: String) -> Int? {
        let latin = text.trimmingCharacters(in: .whitespaces).applyingTransform(.toLatin, reverse: false) ?? text
        return Int(latin.trimmingCharacters(in: .whitespaces))
    }

    struct Refusal: Error, Equatable, Sendable {
        var fields: [Invalid]
    }

    func change() -> Result<OfficeSettingsChange, Refusal> {
        var invalid: [Invalid] = []
        let window = Self.number(windowDays).flatMap { Self.windowRange.contains($0) ? $0 : nil }
        let grace = Self.number(graceMinutes).flatMap { Self.graceRange.contains($0) ? $0 : nil }
        if window == nil { invalid.append(.window) }
        if grace == nil { invalid.append(.grace) }
        let lead = Self.number(leadMinutes).flatMap { Self.leadRange.contains($0) ? $0 : nil }
        if lead == nil { invalid.append(.lead) }
        guard let window, let grace, let lead else { return .failure(Refusal(fields: invalid)) }
        return .success(OfficeSettingsChange(
            releasePolicy: releasePolicy, correctionWindowTeachingDays: window,
            dailyCutoffTime: cutoff.trimmingCharacters(in: .whitespaces), sessionGraceMinutes: grace,
            selfCheckIn: selfCheckIn, arrivalNotifications: arrivalNotifications, checkInLeadMinutes: lead
        ))
    }
}

@Observable @MainActor
final class OfficeSettingsModel {
    private(set) var loaded = false
    private(set) var settings: OfficeAttendanceSettings?
    private(set) var problem: APIError?
    private(set) var saving = false
    private(set) var saved = false
    private(set) var invalid: [OfficeSettingsDraft.Invalid] = []

    private let service: any OfficeSettingsService

    init(service: any OfficeSettingsService) {
        self.service = service
    }

    func load() async {
        problem = nil
        defer { loaded = true }
        do throws(APIError) {
            settings = try await service.settings()
        } catch {
            problem = error
        }
    }

    /// True when the school kept the change.
    @discardableResult
    func save(_ draft: OfficeSettingsDraft) async -> Bool {
        problem = nil
        saved = false
        switch draft.change() {
        case .failure(let refusal):
            invalid = refusal.fields
            return false
        case .success(let change):
            invalid = []
            saving = true
            defer { saving = false }
            do throws(APIError) {
                settings = try await service.save(change)
                saved = true
                return true
            } catch {
                problem = error
                return false
            }
        }
    }
}

// MARK: - Registers (P36)

@Observable @MainActor
final class OutstandingModel {
    private(set) var loaded = false
    private(set) var items: [OutstandingRegister] = []
    private(set) var problem: APIError?
    /// The registers whose teacher was reminded on this page.
    private(set) var remindedIds: Set<String> = []
    private(set) var busyId: String?

    private let service: any OfficeRegistersService

    init(service: any OfficeRegistersService) {
        self.service = service
    }

    func load() async {
        problem = nil
        defer { loaded = true }
        do throws(APIError) {
            items = try await service.outstanding()
        } catch {
            problem = error
        }
    }

    /// One reminder per register per clock hour: the school refuses a second.
    func remind(_ sessionId: String) async {
        guard busyId == nil else { return }
        problem = nil
        busyId = sessionId
        defer { busyId = nil }
        do throws(APIError) {
            try await service.remind(sessionId: sessionId)
            remindedIds.insert(sessionId)
        } catch {
            problem = error
        }
    }
}

@Observable @MainActor
final class ReleaseQueueModel {
    private(set) var loaded = false
    private(set) var items: [AwaitingRelease] = []
    private(set) var problem: APIError?
    private(set) var released = false
    private(set) var busyId: String?

    private let service: any OfficeRegistersService

    init(service: any OfficeRegistersService) {
        self.service = service
    }

    func load() async {
        problem = nil
        defer { loaded = true }
        do throws(APIError) {
            items = try await service.awaitingRelease()
        } catch {
            problem = error
        }
    }

    func release(_ sessionId: String) async {
        guard busyId == nil else { return }
        problem = nil
        released = false
        busyId = sessionId
        defer { busyId = nil }
        do throws(APIError) {
            try await service.release(sessionId: sessionId)
            items.removeAll { $0.sessionId == sessionId }
            released = true
        } catch {
            problem = error
        }
    }
}

// MARK: - Follow-up (P40)

@Observable @MainActor
final class AbsentPupilsModel {
    private(set) var loaded = false
    private(set) var items: [AbsentPupil] = []
    private(set) var problem: APIError?

    private let service: any OfficeFollowupService

    init(service: any OfficeFollowupService) {
        self.service = service
    }

    func load() async {
        problem = nil
        defer { loaded = true }
        do throws(APIError) {
            items = try await service.absentPupils()
        } catch {
            problem = error
        }
    }
}

/// Calling a guardian from the absent-pupils follow-up, as ONE contact attempt (spec 017 FR-021, 015 FR-028).
/// The attempt is logged at the school first, the dialler opens on its `tel:` link, and when the app is active
/// again the person says how the call went; that one outcome closes the attempt. The attempt references the
/// number, it never stores it. A tap on Call that repeats a call in progress is the same attempt: the school
/// answers the same one for the same client id.
@Observable @MainActor
final class FollowupCallModel {
    enum Phase: Equatable, Sendable {
        /// Nothing in progress: Call can be tapped.
        case idle
        /// The attempt is being logged.
        case starting
        /// The dialler was asked to open; waiting for the app to come back.
        case dialing
        /// Back from the dialler: the outcome is asked.
        case asking
        case saving
    }

    /// 004 `ContactOutcome`, in the order the follow-up screen offers them.
    static let outcomes = ["reached", "no_answer", "wrong_number", "left_message"]

    let studentId: String
    let markId: String?

    private(set) var loaded = false
    private(set) var context: CallContext?
    private(set) var problem: APIError?
    private(set) var phase = Phase.idle
    /// The attempt waiting for its outcome.
    private(set) var pending: ContactAttemptRecord?
    private(set) var dialerUnavailable = false
    private(set) var savedCount = 0
    var outcome: String?

    private let service: any OfficeFollowupService
    private let makeClientId: @Sendable () -> String
    /// Per guardian, kept from the first tap until the outcome is saved so a repeated tap is the same attempt.
    private var clientIds: [String: String] = [:]

    init(
        studentId: String, markId: String?, service: any OfficeFollowupService,
        makeClientId: @escaping @Sendable () -> String = { UUID().uuidString.lowercased() }
    ) {
        self.studentId = studentId
        self.markId = markId
        self.service = service
        self.makeClientId = makeClientId
    }

    var busy: Bool { phase != .idle }

    func load() async {
        problem = nil
        defer { loaded = true }
        do throws(APIError) {
            context = try await service.callContext(studentId: studentId)
        } catch {
            problem = error
        }
    }

    /// Logs the attempt and returns the `tel:` link to open; nil when the school refused or sent no link.
    func startCall(guardianId: String) async -> URL? {
        guard phase == .idle else { return nil }
        problem = nil
        dialerUnavailable = false
        phase = .starting
        let clientId = clientIds[guardianId] ?? makeClientId()
        clientIds[guardianId] = clientId
        do throws(APIError) {
            let started = try await service.startCall(
                studentId: studentId, guardianId: guardianId, markId: markId, clientId: clientId
            )
            pending = started.attempt
            guard let tel = started.tel.flatMap(URL.init(string:)), tel.scheme == "tel" else {
                phase = .idle
                dialerUnavailable = true
                return nil
            }
            phase = .dialing
            return tel
        } catch {
            problem = error
            phase = .idle
            if !error.isRetryable { clientIds[guardianId] = nil }
            return nil
        }
    }

    /// The dialler could not be opened: no call is made, so no outcome is asked; the same attempt is reused by
    /// the next tap.
    func dialerFailed() {
        guard phase == .dialing else { return }
        phase = .idle
        dialerUnavailable = true
    }

    /// The app is active again: the outcome is asked, once.
    func becameActive() {
        if phase == .dialing { phase = .asking }
    }

    @discardableResult
    func saveOutcome() async -> Bool {
        guard phase == .asking, let attempt = pending, let outcome else { return false }
        problem = nil
        phase = .saving
        do throws(APIError) {
            _ = try await service.recordOutcome(attemptId: attempt.id, outcome: outcome)
            clientIds[attempt.guardianId] = nil
            pending = nil
            self.outcome = nil
            savedCount += 1
            phase = .idle
            return true
        } catch {
            problem = error
            phase = .asking
            return false
        }
    }

    var pendingGuardian: CallGuardian? {
        pending.flatMap { attempt in context?.guardians.first { $0.guardianId == attempt.guardianId } }
    }
}
