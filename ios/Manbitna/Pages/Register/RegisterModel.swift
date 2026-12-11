import Foundation
import Observation

/// State holder of the Registers, Register and Correction pages (port of Android `RegisterViewModel`,
/// 004 T109/T150, 015 FR-024, FR-025, FR-030, FR-031, FR-036).
///
/// Every tap is stored on the phone under the owner's scope at once (`RegisterStore.recordMark`), so marks
/// survive leaving the screen and a restart, and is then delivered to the school as a draft: after a short
/// pause while this screen lives, and by the engine's other triggers otherwise. `open` merges the marks
/// still waiting on the phone into the school's register and falls back to the copy saved on the phone when
/// the school cannot be reached. The delivery state, the school's receipt and the register's status are read
/// back from the store, so they stay true after a restart; the register is final only when the school says
/// `submitted`.
@Observable @MainActor
final class RegisterModel {
    /// Answers that mean "this register is no longer yours" (an ended cover or role).
    private static let accessEnded: Set<Int> = [403, 404, 410]

    // The list.
    private(set) var myRegisters: [RegisterListing] = []
    /// `myRegisters` is the list saved on this phone (the school cannot be reached).
    private(set) var listFromSavedCopy = false
    /// Where each listed register's marks stand on this phone (registers whose marks all arrived are absent).
    private(set) var localStates: [String: SyncIndicator] = [:]

    // The open register.
    private(set) var register: RegisterSnapshot?
    private(set) var corrected: Set<String> = []
    private(set) var room: String?
    private(set) var marks: [String: RegisterMark] = [:]
    /// Pupil order, steady while marking: the unmarked first section is the first `unmarkedAtOpen`.
    private(set) var order: [String] = []
    private(set) var unmarkedAtOpen = 0
    /// The pupils the last "mark remaining present" touched, for undo (FR-014).
    private(set) var undoIds: [String] = []
    private(set) var syncState: SyncIndicator = .sent
    private(set) var lastReceivedAt: String?
    private(set) var proposedCorrections: [ProposedCorrection] = []
    private(set) var problem: APIError?
    /// Set while `register` is the copy saved on this phone: when it was fetched.
    private(set) var savedCopyAt: Date?
    /// Pupils the school still needs before it accepts the submission (004 R3 `roster_incomplete`).
    private(set) var missingStudentIds: [String] = []
    /// Marks the school changed while this phone's were on their way; the school's marks were adopted.
    private(set) var conflicts: [SyncConflict] = []
    /// Some unsent marks are older than 72 hours: send them or discard them (004 R4).
    private(set) var staleUnsent = false
    private(set) var unsentMarks = 0
    /// The open register's status at the school when it last answered.
    private(set) var schoolStatus: String?
    /// This phone could not write the marks to its storage.
    private(set) var storageFailed = false
    private(set) var isLoading = false
    private(set) var isSubmitting = false
    /// The school's clock minus this phone's, measured when the check-in key arrived (020 research R7).
    private(set) var clockOffset: TimeInterval = 0
    /// The last re-read of the checked-in count did not reach the school.
    private(set) var checkInOffline = false

    let owner: OfflineScope
    private let offline: OfflineWork
    private let reader: RegisterReader
    private let draftDelay: Duration
    private var openedSessionId: String?
    private var draftTask: Task<Void, Never>?

    init(owner: OfflineScope, offline: OfflineWork, reader: RegisterReader, draftDelay: Duration = .seconds(2)) {
        self.owner = owner
        self.offline = offline
        self.reader = reader
        self.draftDelay = draftDelay
    }

    private var store: RegisterStore { offline.store }
    private var engine: SyncEngine { offline.engine }

    /// The school accepted the final register (never true for a draft, FR-024).
    var finalAccepted: Bool { schoolStatus == "submitted" }

    // MARK: The list

    /// Loads the owner's registers; without a connection the list saved on this phone. Returns false
    /// (with `problem`) when there is nothing to show.
    @discardableResult
    func loadMine(from: String, to: String) async -> Bool {
        problem = nil
        isLoading = true
        defer { isLoading = false }
        let items: [RegisterListing]
        do throws(APIError) {
            items = try await reader.mine(from: from, to: to)
        } catch {
            if error.isRetryable {
                let saved = await store.cachedList(owner, from: from, to: to)
                if !saved.isEmpty {
                    myRegisters = saved
                    listFromSavedCopy = true
                    localStates = await states(of: saved)
                    return true
                }
            }
            problem = error
            return false
        }
        myRegisters = items
        listFromSavedCopy = false
        localStates = await states(of: items)
        try? await store.cacheList(items, owner: owner)
        Task { [engine] in await engine.prefetch() }
        return true
    }

    /// Reads again where each listed register's marks stand (a send finished in the background).
    func refreshStates() async {
        localStates = await states(of: myRegisters)
    }

    private func states(of items: [RegisterListing]) async -> [String: SyncIndicator] {
        var result: [String: SyncIndicator] = [:]
        for item in items {
            let indicator = await engine.state(owner, item.session.id).indicator
            if indicator != .sent { result[item.session.id] = indicator }
        }
        return result
    }

    // MARK: Opening a register

    /// Opens a register: the school's copy with this phone's waiting marks on top; without a connection
    /// the copy saved on this phone while still usable. A refusal removes the saved roster and keeps the
    /// unsent marks hidden until the owner decides.
    @discardableResult
    func open(_ sessionId: String) async -> Bool {
        problem = nil
        missingStudentIds = []
        conflicts = []
        openedSessionId = sessionId
        isLoading = true
        defer { isLoading = false }
        let fresh: OpenedRegister
        do throws(APIError) {
            fresh = try await reader.register(sessionId)
        } catch {
            if error.isRetryable, let saved = await store.cachedView(owner, sessionId) {
                await show(OpenedRegister(snapshot: saved.view), savedAt: saved.fetchedAt)
                return true
            }
            // Lost eligibility (ended cover or role): the roster leaves the phone, the marks stay as
            // blocked work until the owner discards them.
            if case .problem(let p) = error, Self.accessEnded.contains(p.status) {
                await engine.refused(owner, sessionId, code: p.code)
            }
            if register?.session.id == sessionId { register = nil }
            problem = error
            lastReceivedAt = nil
            schoolStatus = nil
            await refreshState(sessionId)
            return false
        }
        try? await store.cacheView(fresh.snapshot, owner: owner)
        await show(fresh, savedAt: nil)
        return true
    }

    private func show(_ opened: OpenedRegister, savedAt: Date?) async {
        let view = opened.snapshot
        let onRoster = Set(view.roster.map(\.studentId))
        var merged: [String: RegisterMark] = [:]
        for pupil in view.roster { if let mark = pupil.mark { merged[pupil.studentId] = mark } }
        // A submitted register shows the school's marks; this phone's differing ones become proposals.
        if view.status != "submitted" {
            for (student, mark) in await store.pendingMarks(owner, view.session.id) where onRoster.contains(student) {
                if let mark { merged[student] = mark } else { merged.removeValue(forKey: student) }
            }
        }
        register = view
        checkInOffline = savedAt != nil
        measureClock(view, receivedAt: savedAt ?? Date())
        corrected = opened.corrected
        room = opened.room
        marks = merged
        undoIds = []
        savedCopyAt = savedAt
        lastReceivedAt = nil
        schoolStatus = view.status
        rebuildOrder()
        await refreshState(view.session.id)
        // Marks left waiting by a closed app or a restart travel now, as a draft.
        if await store.hasWaitingMarks(owner, view.session.id) { scheduleDraft(view.session.id) }
    }

    private func measureClock(_ view: RegisterSnapshot, receivedAt: Date) {
        guard let server = view.checkIn.flatMap({ WireTime.date($0.serverTime) }) else { return }
        clockOffset = server.timeIntervalSince(receivedAt)
    }

    /// Re-reads who has checked in while the code is on screen. Unlike `open` it leaves undo, conflicts and
    /// the waiting marks alone. A register that lost its key (submitted, turned off, no longer the teacher
    /// of record) loses it here too.
    func refreshCheckIns() async {
        guard let sid = register?.session.id else { return }
        let fresh: OpenedRegister
        do throws(APIError) {
            fresh = try await reader.register(sid)
        } catch {
            checkInOffline = error.isRetryable
            if case .problem(let p) = error, Self.accessEnded.contains(p.status) { await open(sid) }
            return
        }
        checkInOffline = false
        guard register?.session.id == sid else { return }
        // The code closes (submitted elsewhere, turned off, cover changed): the register screen returns,
        // so it needs the school's marks, scanned ones included.
        if fresh.snapshot.checkIn == nil {
            await open(sid)
            return
        }
        try? await store.cacheView(fresh.snapshot, owner: owner)
        measureClock(fresh.snapshot, receivedAt: Date())
        register?.roster = fresh.snapshot.roster
        register?.checkIn = fresh.snapshot.checkIn
    }

    /// Keeps rows steady while marking; rebuilt when a register opens or the school makes it read-only.
    private func rebuildOrder() {
        guard let reg = register else { return }
        var shown = marks
        if !reg.can.write {
            shown = [:]
            for pupil in reg.roster { if let mark = pupil.mark { shown[pupil.studentId] = mark } }
        }
        let ordered = registerOrder(reg.roster, marks: shown.mapValues { Optional($0) }).map(\.studentId)
        order = ordered
        unmarkedAtOpen = ordered.filter { shown[$0] == nil }.count
    }

    /// Reads where the register's marks stand from the store (after a restart or a background send).
    func refreshState(_ sessionId: String? = nil) async {
        guard let id = sessionId ?? register?.session.id else { return }
        apply(await engine.state(owner, id))
    }

    private func apply(_ outcome: FlushOutcome) {
        syncState = outcome.indicator
        if let at = outcome.receivedAt { lastReceivedAt = at }
        proposedCorrections = outcome.proposedCorrections
        staleUnsent = outcome.hasStaleUnsent
        unsentMarks = outcome.unsentMarks
        if !outcome.conflicts.isEmpty { conflicts = outcome.conflicts }
        guard let status = outcome.schoolStatus else { return }
        schoolStatus = status
        // Only the school's acceptance of the final register makes it read-only (FR-024).
        if status == "submitted", var open = register, open.status != "submitted" {
            open.status = "submitted"
            open.can.write = false
            open.can.submit = false
            register = open
            rebuildOrder()
        }
    }

    // MARK: Marking

    func setMark(_ studentId: String, _ mark: RegisterMark) async {
        guard let sid = register?.session.id else { return }
        marks[studentId] = mark
        syncState = .savedLocal
        await persist(sid, [studentId: mark])
    }

    /// "Mark remaining present" touches only unmarked pupils and remembers them for undo (FR-014).
    func markRemainingPresent() async {
        guard let reg = register else { return }
        let unmarked = reg.roster.map(\.studentId).filter { marks[$0] == nil }
        guard !unmarked.isEmpty else { return }
        for id in unmarked { marks[id] = .present }
        undoIds = unmarked
        syncState = .savedLocal
        await persist(reg.session.id, Dictionary(uniqueKeysWithValues: unmarked.map { ($0, RegisterMark?.some(.present)) }))
    }

    /// Reverts the last "mark remaining present" only.
    func undoMarkRemaining() async {
        guard let reg = register, !undoIds.isEmpty else { return }
        let reverted = Dictionary(uniqueKeysWithValues: undoIds.map { ($0, RegisterMark?.none) })
        for id in undoIds { marks.removeValue(forKey: id) }
        undoIds = []
        syncState = .savedLocal
        await persist(reg.session.id, reverted)
    }

    private func persist(_ sessionId: String, _ taps: [String: RegisterMark?]) async {
        do {
            try await store.recordMarks(owner, sessionId, taps)
            storageFailed = false
        } catch {
            storageFailed = true
            return
        }
        scheduleDraft(sessionId)
    }

    /// Makes sure stored taps reach the school as a draft (015 FR-024, FR-031): a background run is
    /// always asked for, and while this screen lives a delivery follows after a short pause, so a burst
    /// of taps travels as one batch (004 R3).
    private func scheduleDraft(_ sessionId: String) {
        offline.marksWaiting()
        guard draftTask == nil else { return }
        draftTask = Task { [weak self, draftDelay] in
            while true {
                try? await Task.sleep(for: draftDelay)
                guard !Task.isCancelled, let self else { break }
                let delivered = await deliver(sessionId)
                guard delivered, await store.hasWaitingMarks(owner, sessionId) else { break }
            }
            self?.draftTask = nil
        }
    }

    /// The screen is left: what waits is sent now rather than after the pause.
    func screenLeft() {
        draftTask?.cancel()
        draftTask = nil
        guard let sid = register?.session.id else { return }
        Task { [owner, engine, store] in
            if await store.hasWaitingMarks(owner, sid) { await engine.send(owner, sid) }
        }
    }

    // MARK: Submitting, retrying, discarding

    /// Submits the register: one sealed batch with every waiting mark and the roster, sent at once. True
    /// only when the school accepted it (004 R3).
    func submit(lateReason: String? = nil) async -> Bool {
        guard let reg = register else { return false }
        let missing = reg.roster.map(\.studentId).filter { marks[$0] == nil }
        if !missing.isEmpty {
            missingStudentIds = missing
            problem = .problem(APIProblem(status: 422, code: "roster_incomplete", title: "", errors: nil))
            return false
        }
        problem = nil
        missingStudentIds = []
        syncState = .submittedLocal
        isSubmitting = true
        defer { isSubmitting = false }
        do {
            let outcome = try await engine.submit(
                owner, reg.session.id, rosterIds: reg.roster.map(\.studentId), baseRevision: reg.revision, lateReason: lateReason
            )
            storageFailed = false
            offline.marksWaiting()
            return await handle(outcome, reg.session.id)
        } catch {
            storageFailed = true
            await refreshState(reg.session.id)
            return false
        }
    }

    /// "Try again": sends the register's queued marks now.
    @discardableResult
    func retrySend() async -> Bool {
        guard let sid = register?.session.id else { return false }
        problem = nil
        return await deliver(sid)
    }

    /// The owner confirmed it: deletes this register's unsent marks from the phone and reloads it. Also
    /// works after the school refused the register (ended cover or role).
    func discardUnsent() async {
        guard let sid = register?.session.id ?? openedSessionId else { return }
        try? await engine.discardConfirmed(owner, sid)
        proposedCorrections = []
        unsentMarks = 0
        await open(sid)
        offline.registersChanged()
    }

    /// The app is in the foreground again: sends the open register's waiting marks, refreshes its state.
    func onResume() async {
        guard let sid = register?.session.id else { return }
        if await engine.state(owner, sid).retryable { await deliver(sid) } else { await refreshState(sid) }
    }

    @discardableResult
    private func deliver(_ sessionId: String) async -> Bool {
        await handle(await engine.send(owner, sessionId), sessionId)
    }

    /// Reads what a send did. The screen's state follows only while this register is the one shown; a
    /// register the teacher left is still delivered.
    private func handle(_ outcome: FlushOutcome, _ sessionId: String) async -> Bool {
        guard register?.session.id == sessionId else { return outcome.indicator == .sent }
        apply(outcome)
        conflicts = outcome.conflicts
        if !outcome.missing.isEmpty {
            await showSchoolRoster(from: outcome, sessionId)
            missingStudentIds = outcome.missing
            problem = outcome.lastProblem ?? .problem(APIProblem(status: 422, code: "roster_incomplete", title: "", errors: nil))
        } else if outcome.indicator == .needsSignIn {
            problem = outcome.lastProblem ?? .unauthenticated
        } else if outcome.indicator == .needsDiscardConfirm {
            problem = outcome.lastProblem ?? .problem(APIProblem(status: 403, code: outcome.problemCode ?? "forbidden", title: "", errors: nil))
        } else if !outcome.proposedCorrections.isEmpty {
            // Submitted elsewhere: show the school's register; this phone's marks are proposals.
            let proposals = outcome.proposedCorrections
            await open(sessionId)
            proposedCorrections = proposals
            problem = outcome.lastProblem ?? .problem(APIProblem(status: 409, code: "register_submitted", title: "", errors: nil))
        }
        return outcome.indicator == .sent
    }

    /// The school's roster grew: shows it (new pupils unmarked) with the marks waiting here. Its names
    /// come from the school's answer itself (no copy is kept for a substitute).
    private func showSchoolRoster(from outcome: FlushOutcome, _ sessionId: String) async {
        var schoolRoster: [RosterPupil] = []
        if case .problem(let p)? = outcome.lastProblem { schoolRoster = p.roster ?? [] }
        if !schoolRoster.isEmpty, var current = register {
            var known: [String: RegisterMark?] = [:]
            for pupil in current.roster { known.updateValue(pupil.mark, forKey: pupil.studentId) }
            current.roster = schoolRoster.map { RosterPupil(studentId: $0.studentId, name: $0.name, mark: known[$0.studentId] ?? nil) }
            await show(OpenedRegister(snapshot: current, corrected: corrected, room: room), savedAt: savedCopyAt)
        } else if let cached = await store.cachedView(owner, sessionId) {
            await show(OpenedRegister(snapshot: cached.view, corrected: corrected, room: room), savedAt: savedCopyAt)
        }
    }

    // MARK: Correction (004 R3, 015 FR-036)

    /// Records one correction. False with `problem` set when it was not recorded: a refused op keeps its
    /// reason as the code (`mark_changed`, `correction_window_closed`, …) and, when the school sent it,
    /// the current mark in `errors["current_mark"]`, which `marks` adopts.
    func correct(sessionId: String, studentId: String, from: RegisterMark?, to: RegisterMark, reason: String) async -> Bool {
        let trimmed = reason.trimmingCharacters(in: .whitespacesAndNewlines)
        guard trimmed.count >= 3 else {
            problem = .problem(APIProblem(status: 422, code: "reason_required", title: "", errors: nil))
            return false
        }
        problem = nil
        do throws(APIError) {
            let outcome = try await reader.correct(sessionId: sessionId, studentId: studentId, from: from, to: to, reason: trimmed)
            if let refusal = outcome.refusal {
                problem = .problem(APIProblem(
                    status: 409, code: refusal, title: "", errors: outcome.currentMark.map { ["current_mark": $0.rawValue] }
                ))
                if let current = outcome.currentMark { marks[studentId] = current }
                return false
            }
            marks[studentId] = outcome.applied ?? to
            return true
        } catch {
            problem = error
            return false
        }
    }
}
