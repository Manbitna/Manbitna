import os
import SwiftUI

// 028 FR-036, FR-037: a loaded screen is not fetched again merely because it reappears, and every data screen
// can be pulled to refresh.

/// Rises after every write the app sent to the school that succeeded (any 2xx answer to a request that is not
/// a GET or HEAD, counted in `ManbitnaMiddleware`). A screen whose last load saw an older value loads again when
/// it reappears.
enum DataRevision {
    private static let counter = OSAllocatedUnfairLock(initialState: 0)

    static var current: Int { counter.withLock { $0 } }

    static func bump() { counter.withLock { $0 += 1 } }
}

/// Remembers the last load of a screen that ended without cancellation or failure: the inputs it loaded and the
/// data revision it started from. A reappearing screen loads again only when one of them differs.
@MainActor
final class MbLoadGate {
    private var done: (id: AnyHashable, revision: Int)?

    func shouldRun(_ id: AnyHashable, revision: Int) -> Bool {
        guard let done else { return true }
        return done.id != id || done.revision != revision
    }

    /// `revision` is the one read when the load started, so a write made while it ran still counts as unseen.
    /// A cancelled load leaves the gate as it was; a failed one runs again on return.
    func finished(_ id: AnyHashable, revision: Int, ok: Bool, cancelled: Bool) {
        guard !cancelled else { return }
        done = ok ? (id, revision) : nil
    }

    /// The gates of the loads a model drives, kept as long as the model lives (a screen's `@State` model lives
    /// until the screen leaves the stack, a kept one until the school shell closes).
    private static let byOwner = NSMapTable<AnyObject, Gates>.weakToStrongObjects()

    private final class Gates {
        var named: [String: MbLoadGate] = [:]
    }

    static func gate(owner: AnyObject, name: String) -> MbLoadGate {
        let gates = byOwner.object(forKey: owner) ?? {
            let new = Gates()
            byOwner.setObject(new, forKey: owner)
            return new
        }()
        if let gate = gates.named[name] { return gate }
        let gate = MbLoadGate()
        gates.named[name] = gate
        return gate
    }
}

/// The state of the bottom bar's pages (and the Messages segments), kept while the school shell lives, so a
/// screen does not start again when the person comes back to its tab. Owned by the shell, so it is dropped with
/// the sign-in, school, membership and role (FR-022).
@MainActor
final class MbScreenStore {
    private var screens: [SchoolRoute: MbKeptScreen] = [:]

    func screen(_ route: SchoolRoute) -> MbKeptScreen {
        if let screen = screens[route] { return screen }
        let screen = MbKeptScreen()
        screens[route] = screen
        return screen
    }
}

/// The kept values of one screen, by name.
@MainActor
final class MbKeptScreen {
    private var boxes: [String: AnyObject] = [:]

    func box<Value>(_ key: String, default box: MbKeptBox<Value>) -> MbKeptBox<Value> {
        if let kept = boxes[key] as? MbKeptBox<Value> { return kept }
        boxes[key] = box
        return box
    }
}

@MainActor @Observable
final class MbKeptBox<Value> {
    var value: Value
    init(_ value: Value) { self.value = value }
}

/// What a view keeps its load gates on when its loaded state is plain values kept with `MbKept`: keep one of these
/// beside them and pass it as the `owner` of `mbLoad`, so the gate lives exactly as long as the values.
@MainActor
final class MbLoadAnchor {}

extension EnvironmentValues {
    /// Set by the shell on a bottom bar page; nil elsewhere, where `MbKept` is plain `@State`.
    @Entry var mbKeptScreen: MbKeptScreen?
}

/// `@State` that a bottom bar page keeps across tab switches: the first value stored for the key on this
/// screen wins, so a page coming back to its tab finds its model as it left it. Every value a page's load
/// produces must be kept the same way, or the load gate would skip a load whose result was dropped.
@MainActor @propertyWrapper
struct MbKept<Value>: DynamicProperty {
    @Environment(\.mbKeptScreen) private var screen
    @State private var local: MbKeptBox<Value>
    private let key: String

    init(wrappedValue: Value, _ key: String) {
        _local = State(initialValue: MbKeptBox(wrappedValue))
        self.key = key
    }

    private var box: MbKeptBox<Value> { screen?.box(key, default: local) ?? local }

    var wrappedValue: Value {
        get { box.value }
        nonmutating set { box.value = newValue }
    }

    var projectedValue: Binding<Value> {
        let box = box
        return Binding(get: { box.value }, set: { box.value = $0 })
    }
}

/// The loads shown inside one scroll view, for a page whose loads sit in views inside its scroll view, where
/// their own `refreshable` cannot reach it: `mbRefreshScope()` outside the scroll view runs them all on a pull.
@MainActor
final class MbRefreshScope {
    private var loads: [(id: UUID, run: @MainActor () async -> Void)] = []

    func add(_ id: UUID, _ run: @escaping @MainActor () async -> Void) {
        remove(id)
        loads.append((id, run))
    }

    func remove(_ id: UUID) { loads.removeAll { $0.id == id } }

    func runAll() async {
        for load in loads { await load.run() }
    }
}

extension EnvironmentValues {
    @Entry var mbRefreshScope: MbRefreshScope?
}

private struct MbRefreshScopeModifier: ViewModifier {
    @State private var scope = MbRefreshScope()
    @Environment(\.refresh) private var outer

    func body(content: Content) -> some View {
        content
            .environment(\.mbRefreshScope, scope)
            .refreshable {
                await scope.runAll()
                await outer?()
            }
    }
}

/// `.task(id:)` and `.refreshable` in one: the task loads only when `id` or the data revision differs from the
/// last load that completed; a pull always loads and keeps what is on screen. `perform` answers whether the
/// load succeeded. With an `owner`, the gate lives as long as that model (a kept model keeps its gate across tab
/// switches); without one, as long as this view. Several `mbLoad` on one view share one pull, which runs them all;
/// inside an `mbRefreshScope` the scope's pull runs it instead.
private struct MbLoadModifier<ID: Hashable>: ViewModifier {
    let id: ID
    let owner: AnyObject?
    let name: String
    let refreshable: Bool
    let perform: @MainActor () async -> Bool

    @State private var ownGate = MbLoadGate()
    @State private var scopeKey = UUID()
    /// A pull on an outer `mbLoad` or `.refreshable` of the same view, run after this one's.
    @Environment(\.refresh) private var outer
    @Environment(\.mbRefreshScope) private var scope

    private var gate: MbLoadGate { owner.map { MbLoadGate.gate(owner: $0, name: name) } ?? ownGate }

    func body(content: Content) -> some View {
        let loaded = content.task(id: id) {
            let revision = DataRevision.current
            guard gate.shouldRun(id, revision: revision) else { return }
            await run(revision: revision)
        }
        if let scope {
            // Registered again when the inputs change, so a pull loads what is shown now.
            loaded
                .onAppear { register(in: scope) }
                .onChange(of: id) { register(in: scope) }
                .onDisappear { scope.remove(scopeKey) }
        } else if refreshable {
            loaded.refreshable {
                await run(revision: DataRevision.current)
                await outer?()
            }
        } else {
            loaded
        }
    }

    private func register(in scope: MbRefreshScope) {
        guard refreshable else { return }
        scope.add(scopeKey) { await run(revision: DataRevision.current) }
    }

    private func run(revision: Int) async {
        let gate = gate
        let ok = await perform()
        gate.finished(id, revision: revision, ok: ok, cancelled: Task.isCancelled)
    }
}

extension View {
    /// Put outside a scroll view whose content declares its loads (`mbLoad`) inside it: a pull runs them all.
    func mbRefreshScope() -> some View { modifier(MbRefreshScopeModifier()) }

    /// Loads when the screen first appears, when `id` changes, when it reappears after a write that succeeded,
    /// after a failed or interrupted load, and on a pull (FR-036, FR-037). `perform` returns whether it loaded.
    func mbLoad<ID: Hashable>(
        id: ID, owner: AnyObject? = nil, name: String = "", refreshable: Bool = true,
        perform: @escaping @MainActor () async -> Bool
    ) -> some View {
        modifier(MbLoadModifier(id: id, owner: owner, name: name, refreshable: refreshable, perform: perform))
    }

    /// The same for a load that shows its own failure and has no way to tell it apart: only cancellation counts
    /// as not loaded.
    func mbLoad<ID: Hashable>(
        id: ID, owner: AnyObject? = nil, name: String = "", refreshable: Bool = true,
        perform: @escaping @MainActor () async -> Void
    ) -> some View {
        mbLoad(id: id, owner: owner, name: name, refreshable: refreshable) { () async -> Bool in
            await perform()
            return true
        }
    }

    func mbLoad(owner: AnyObject? = nil, name: String = "", refreshable: Bool = true, perform: @escaping @MainActor () async -> Bool) -> some View {
        mbLoad(id: 0, owner: owner, name: name, refreshable: refreshable, perform: perform)
    }

    func mbLoad(owner: AnyObject? = nil, name: String = "", refreshable: Bool = true, perform: @escaping @MainActor () async -> Void) -> some View {
        mbLoad(id: 0, owner: owner, name: name, refreshable: refreshable, perform: perform)
    }
}
