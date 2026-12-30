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
    /// 039 FR-017: the extra session's type and note; nil for an ordinary class or an offline copy.
    private(set) var extra: ExtraMark?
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
    /// Changes the school refused (004 FR-026): its marks were adopted, and the person has not marked these pupils again.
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
    let owner: OfflineScope
    private let offline: OfflineWork
    private let reader: any RegisterReading
    private let draftDelay: Duration
    private var openedSessionId: String?
    private var draftTask: Task<Void, Never>?

    init(owner: OfflineScope, offline: OfflineWork, reader: any RegisterReading, draftDelay: Duration = .seconds(2)) {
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

    /// Loads the owner's registers; without a connection the list saved on this phone, as it reads at `now`
    /// (school time, `yyyy-MM-dd HH:mm`). Returns false (with `problem`) when there is nothing to show.
    @discardableResult
    func loadMine(now: String) async -> Bool {
        problem = nil
        isLoading = true
        defer { isLoading = false }
        let items: [RegisterListing]
        do throws(APIError) {
            items = try await reader.mine(from: nil, to: nil)
        } catch {
            if error.isRetryable {
                let saved = await store.cachedList(owner).map { $0.at(now) }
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
        corrected = opened.corrected
        room = opened.room
        extra = opened.extra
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
        await adoptConflicts(id)
    }

    /// Shows the school's mark where it refused this phone's, unless a newer tap is on its way (FR-026).
    private func adoptConflicts(_ sessionId: String) async {
        guard !conflicts.isEmpty else { return }
        let pending = await store.pendingMarks(owner, sessionId)
        guard let reg = register, reg.session.id == sessionId else { return }
        let onRoster = Set(reg.roster.map(\.studentId))
        for conflict in conflicts where onRoster.contains(conflict.studentId) && !pending.keys.contains(conflict.studentId) {
            marks[conflict.studentId] = conflict.serverMark
            undoIds.removeAll { $0 == conflict.studentId }
        }
    }

    private func apply(_ outcome: FlushOutcome) {
        syncState = outcome.indicator
        if let at = outcome.receivedAt { lastReceivedAt = at }
        proposedCorrections = outcome.proposedCorrections
        staleUnsent = outcome.hasStaleUnsent
        unsentMarks = outcome.unsentMarks
        conflicts = outcome.conflicts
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
        let shown = marks[studentId]
        marks[studentId] = mark
        conflicts.removeAll { $0.studentId == studentId }
        syncState = .savedLocal
        await persist(sid, [studentId: mark], shown: shown.map { [studentId: $0] } ?? [:])
    }

    /// "Mark remaining present" touches only unmarked pupils and remembers them for undo (FR-014). A pupil whose
    /// family announced the absence stays unmarked for the teacher to choose (059 FR-008).
    func markRemainingPresent() async {
        guard let reg = register else { return }
        let unmarked = reg.roster.filter { $0.announced != true }.map(\.studentId).filter { marks[$0] == nil }
        guard !unmarked.isEmpty else { return }
        for id in unmarked { marks[id] = .present }
        undoIds = unmarked
        syncState = .savedLocal
        await persist(reg.session.id, Dictionary(uniqueKeysWithValues: unmarked.map { ($0, RegisterMark?.some(.present)) }))
    }

    /// Reverts the last "mark remaining present" only, and never a mark that is no longer that tap's: a card
    /// the school accepted since (read again from the school), a mark another tap or a correction changed
    /// (028 FR-026).
    func undoMarkRemaining() async {
        guard let reg = register, !undoIds.isEmpty else { return }
        var scanned = Set<String>()
        if let fresh = try? await reader.register(reg.session.id) {
            scanned = Set(fresh.snapshot.roster.filter { $0.mark != nil && $0.source?.hasPrefix("check_in_") == true }.map(\.studentId))
        }
        let ids = Self.undoable(undoIds, marks: marks, conflicts: conflicts, scanned: scanned)
        let reverted = Dictionary(uniqueKeysWithValues: ids.map { ($0, RegisterMark?.none) })
        for id in ids { marks.removeValue(forKey: id) }
        undoIds = []
        guard !ids.isEmpty else { return }
        syncState = .savedLocal
        await persist(reg.session.id, reverted, shown: Dictionary(uniqueKeysWithValues: ids.map { ($0, .present) }))
    }

    /// The pupils of the last "mark remaining" that still hold the present it set.
    nonisolated static func undoable(_ ids: [String], marks: [String: RegisterMark], conflicts: [SyncConflict], scanned: Set<String>) -> [String] {
        let lost = Set(conflicts.map(\.studentId)).union(scanned)
        return ids.filter { marks[$0] == .present && !lost.contains($0) }
    }

    private func persist(_ sessionId: String, _ taps: [String: RegisterMark?], shown: [String: RegisterMark] = [:]) async {
        do {
            try await store.recordMarks(owner, sessionId, taps, shown: shown)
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
    /// only when the school accepted it (004 R3): a refused change the person has not seen yet is shown
    /// instead, and nothing is submitted (FR-026).
    func submit(lateReason: String? = nil) async -> Bool {
        guard let reg = register else { return false }
        TelemetryHub.current.action("register_save")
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
                owner, reg.session.id, rosterIds: reg.roster.map(\.studentId), baseRevision: reg.revision, lateReason: lateReason,
                seen: conflicts
            )
            storageFailed = false
            offline.marksWaiting()
            let sent = await handle(outcome, reg.session.id)
            return sent && outcome.schoolStatus == "submitted" && outcome.lastProblem == nil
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

    /// The school answered for some register: shows what that changed in the open one, without a tap.
    func answered() async {
        guard let open = register else { return await refreshState(openedSessionId) }
        let status = await engine.state(owner, open.session.id).schoolStatus
        if status == "submitted", open.status != "submitted" {
            await self.open(open.session.id)
        } else {
            await refreshState(open.session.id)
        }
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
        await adoptConflicts(sessionId)
        if !outcome.missing.isEmpty {
            await showSchoolRoster(from: outcome, sessionId)
            missingStudentIds = outcome.missing
            problem = outcome.lastProblem ?? .problem(APIProblem(status: 422, code: "roster_incomplete", title: "", errors: nil))
        } else if outcome.indicator == .needsSignIn {
            problem = outcome.lastProblem ?? .unauthenticated
        } else if outcome.indicator == .needsDiscardConfirm {
            problem = outcome.lastProblem ?? .problem(APIProblem(status: 403, code: outcome.problemCode ?? "forbidden", title: "", errors: nil))
        } else if outcome.lastProblem?.problemCode == "register_submitted" || !outcome.proposedCorrections.isEmpty {
            // Submitted elsewhere: show the school's register; this phone's marks that differ are proposals.
            await open(sessionId)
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
            current.roster = schoolRoster.map {
                RosterPupil(studentId: $0.studentId, name: $0.name, mark: known[$0.studentId] ?? nil, activity: $0.activity, announced: $0.announced)
            }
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
