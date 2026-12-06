import BackgroundTasks
import Foundation

/// The background refresh of offline registers (feature 017 research R5, R6): a `BGAppRefreshTask`
/// the system runs opportunistically, which sends pending batches and prefetches the teacher's
/// coming registers. Sending also happens when the app becomes active and when a usable network
/// path appears (`SyncEngine`); until then a register may stay "saved on this phone".
enum BackgroundRefresh {
    /// Listed in Info.plist `BGTaskSchedulerPermittedIdentifiers`.
    static let identifier = "com.manbitna.app.registers"
    /// Earliest next run while marks wait to be sent.
    static let pendingInterval: TimeInterval = 15 * 60
    /// Earliest next run otherwise: the prefetch every 6 hours (004 R4).
    static let idleInterval: TimeInterval = 6 * 3600

    /// Registers the task handler. Call once, before the app finishes launching. `engine` returns
    /// the engine of the signed-in person, nil when nobody is signed in.
    @discardableResult
    static func register(engine: @escaping @Sendable () async -> SyncEngine?) -> Bool {
        BGTaskScheduler.shared.register(forTaskWithIdentifier: identifier, using: nil) { task in
            handle(RefreshTask(task: task), engine: engine)
        }
    }

    /// Asks the system for the next run (replacing any earlier request).
    static func schedule(pendingWork: Bool = false) {
        let request = BGAppRefreshTaskRequest(identifier: identifier)
        request.earliestBeginDate = Date(timeIntervalSinceNow: pendingWork ? pendingInterval : idleInterval)
        // Fails in the simulator and when background refresh is off: sending then waits for the app.
        try? BGTaskScheduler.shared.submit(request)
    }

    /// One run: sends what waits, then prefetches. Returns whether work is still waiting.
    static func run(_ engine: SyncEngine) async -> Bool {
        let report = await engine.sendPending()
        await engine.prefetch()
        return report.remaining > 0
    }

    private static func handle(_ task: RefreshTask, engine: @escaping @Sendable () async -> SyncEngine?) {
        schedule()
        let work = Task {
            var pending = false
            if let engine = await engine() { pending = await run(engine) }
            if pending { schedule(pendingWork: true) }
            task.task.setTaskCompleted(success: !Task.isCancelled)
        }
        // A sealed batch interrupted here is resent unchanged with the same id next time.
        task.task.expirationHandler = { work.cancel() }
    }
}

/// `BGTask` is not `Sendable`; the system allows completing it from any thread.
private struct RefreshTask: @unchecked Sendable {
    let task: BGTask
}
