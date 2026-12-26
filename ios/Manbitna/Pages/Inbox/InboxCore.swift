import Foundation
import Inbox005
import Observation
import SwiftUI

// What every inbox screen shares: the membership it works in, the retry-safe way of running a call
// (Android `InboxActions`), paging, and the plain layout of a screen. Ported from `inbox/InboxControls.kt`.

/// One signed-in membership's inbox: who is acting, what they may see, and where their notice drafts
/// are kept. Created by the page, so a context switch (which rebuilds the shell) starts a new one.
@MainActor
final class InboxEnv {
    let service: any InboxService
    /// The optional alert categories (037); the screen only ever switches optional ones.
    let categories: any NotificationCategoryService
    let membershipId: String
    /// The data views of the inbox (046).
    let queue: any QueueSource
    let role: String
    let permissions: Set<String>
    let timezone: String
    let recovery: DraftRecovery
    /// Device registration for alerts of this session; nil where the app has none (previews, tests).
    let push: PushRegistrations?
    /// A failed call is reported to the app model: a `401` ends the sign-in, a `403` re-checks the role.
    let onFailure: @MainActor (APIError) -> Void

    init(
        service: any InboxService, categories: any NotificationCategoryService, membershipId: String, queue: any QueueSource, role: String, permissions: Set<String>, timezone: String,
        recovery: DraftRecovery, push: PushRegistrations?, onFailure: @escaping @MainActor (APIError) -> Void
    ) {
        self.service = service
        self.categories = categories
        self.membershipId = membershipId
        self.queue = queue
        self.role = role
        self.permissions = permissions
        self.timezone = timezone
        self.recovery = recovery
        self.push = push
        self.onFailure = onFailure
    }

    var office: Bool { role == "director" || role == "administrator" }
    var canCompose: Bool { office || role == "teacher" }
    var canEditSettings: Bool { office && (role == "director" || permissions.contains("manage_roles")) }

    /// The inbox of the app's active membership; nil when nobody is verified in a school.
    static func make(app: AppModel, push: PushRegistrations?) -> InboxEnv? {
        guard let context = app.context, let session = app.session else { return nil }
        return InboxEnv(
            service: LiveInboxService(api: app.api, membershipId: context.membershipId),
            categories: LiveNotificationCategories(api: app.api, membershipId: context.membershipId),
            membershipId: context.membershipId,
            queue: LiveQueueSource(api: app.api, membershipId: context.membershipId), role: context.role, permissions: Set(context.permissions),
            timezone: context.school.timezone,
            recovery: DraftRecovery(
                scope: DraftScope(session: session.token, schoolId: context.schoolId, membershipId: context.membershipId),
                keeps: !app.inSupport
            ),
            push: push, onFailure: { [weak app] in app?.noteFailure($0) }
        )
    }
}

// MARK: Running calls

/// Runs one call at a time and keeps what the screen needs to show: busy, the failure, and whether a
/// retry is safe. A failure that may have reached the school (no answer, or a 5xx) is retried with the
/// same closure, so a write keeps its idempotency key; a refusal is not retried (Android `InboxActions`).
@Observable @MainActor
final class InboxActions {
    private(set) var busy = false
    private(set) var error: APIError?
    @ObservationIgnored private var retryAction: (@MainActor () async throws -> Void)?
    @ObservationIgnored private let onFailure: @MainActor (APIError) -> Void

    init(onFailure: @escaping @MainActor (APIError) -> Void = { _ in }) {
        self.onFailure = onFailure
    }

    var canRetry: Bool { retryAction != nil }

    /// Starts `action` unless a call is already running.
    func run(_ action: @escaping @MainActor () async throws -> Void) {
        guard !busy else { return }
        Task { await perform(action) }
    }

    /// A write: the key is made once, so a retry repeats the same command.
    func write(_ action: @escaping @MainActor (_ key: String) async throws -> Void) {
        let key = Self.commandKey()
        run { try await action(key) }
    }

    func perform(_ action: @escaping @MainActor () async throws -> Void) async {
        guard !busy else { return }
        busy = true
        error = nil
        defer { busy = false }
        do {
            try await action()
            retryAction = nil
        } catch {
            let failure = APIError.from(error)
            self.error = failure
            retryAction = Self.isAmbiguous(failure) ? action : nil
            onFailure(failure)
        }
    }

    func performWrite(_ action: @escaping @MainActor (_ key: String) async throws -> Void) async {
        let key = Self.commandKey()
        await perform { try await action(key) }
    }

    /// Repeats the failed call when that is safe, else what the screen offers instead (load again).
    func retry(fallback: (() -> Void)?) {
        if let previous = retryAction { run(previous) } else { fallback?() }
    }

    func clearError() {
        error = nil
        retryAction = nil
    }

    nonisolated static func commandKey() -> String { UUID().uuidString.lowercased() }

    nonisolated static func isAmbiguous(_ error: APIError) -> Bool {
        switch error {
        case .transport: true
        case .unauthenticated: false
        case .problem(let problem): problem.status >= 500
        }
    }
}

/// Pages of one list (notices, drafts, threads, options …): the first page replaces, "more" appends,
/// and a row that came twice shows once.
@Observable @MainActor
final class InboxPager<Item: Sendable> {
    typealias Page = (items: [Item], next: String?)

    private(set) var items: [Item] = []
    private(set) var next: String?
    private(set) var loaded = false
    let actions: InboxActions
    @ObservationIgnored private let fetch: @MainActor (String?) async throws -> Page
    @ObservationIgnored private let identity: (Item) -> AnyHashable?
    @ObservationIgnored private let onFirstPage: @MainActor (Page) -> Void

    init(
        actions: InboxActions, identity: @escaping (Item) -> AnyHashable? = { _ in nil },
        onFirstPage: @escaping @MainActor (Page) -> Void = { _ in },
        fetch: @escaping @MainActor (String?) async throws -> Page
    ) {
        self.actions = actions
        self.identity = identity
        self.onFirstPage = onFirstPage
        self.fetch = fetch
    }

    func reload() async {
        await actions.perform { [self] in
            let page = try await fetch(nil)
            onFirstPage(page)
            items = deduplicated(page.items)
            next = page.next
            loaded = true
        }
    }

    func more() async {
        guard let cursor = next else { return }
        await actions.perform { [self] in
            let page = try await fetch(cursor)
            items = deduplicated(items + page.items)
            next = page.next
        }
    }

    private func deduplicated(_ all: [Item]) -> [Item] {
        var seen = Set<AnyHashable>()
        return all.filter { item in
            guard let id = identity(item) else { return true }
            return seen.insert(id).inserted
        }
    }
}

// MARK: Formatting

/// Dates and times as the school shows them: its time zone, the app's language, the school's digits
/// (Android `inboxDate`).
struct InboxClock {
    let zone: String
    let language: AppLanguage
    let digits: SchoolDigits

    func string(_ date: Date) -> String {
        let formatter = DateFormatter()
        formatter.locale = language.locale
        formatter.timeZone = TimeZone(identifier: zone) ?? .current
        formatter.dateStyle = .medium
        formatter.timeStyle = .short
        return digits.format(formatter.string(from: date))
    }
}

/// Digits of any script to ASCII, so a date typed with Arabic-Indic digits reads as `YYYY-MM-DD`.
func inboxNormaliseDigits(_ text: String) -> String {
    var result = String.UnicodeScalarView()
    for scalar in text.unicodeScalars {
        if scalar.properties.generalCategory == .decimalNumber, let value = scalar.properties.numericValue,
           let ascii = Unicode.Scalar(0x30 + UInt32(value)) {
            result.append(ascii)
        } else {
            result.append(scalar)
        }
    }
    return String(result)
}

extension InboxSchemas.NoticeItem {
    /// "Important", "Pinned" … as the school shows them beside a notice (Android `noticeBadges`).
    func badges(_ l10n: L10n) -> [String] {
        var labels: [String] = []
        if flags.important { labels.append(l10n.t("inbox-important")) }
        if pinned == true { labels.append(l10n.t("inbox-pinned")) }
        if correctedAt != nil { labels.append(l10n.t("inbox-corrected")) }
        if lastRemindedAt != nil { labels.append(l10n.t("inbox-reminded")) }
        if archived { labels.append(l10n.t("inbox-archived")) }
        return labels
    }
}

extension InboxSchemas.ThreadSummary.StatePayload {
    func title(_ l10n: L10n) -> String {
        switch self {
        case .open: l10n.t("inbox-thread-active")
        case .resolved: l10n.t("inbox-thread-resolved")
        case .unassigned: l10n.t("inbox-thread-unassigned")
        }
    }
}

extension APIError {
    /// The school refuses the record or no longer has it for this role: the content is gone for the person.
    var isNoLongerAvailable: Bool {
        if case .problem(let problem) = self { return problem.status == 403 || problem.status == 404 }
        return false
    }

    /// The school's own sentence for a refusal, else the general one.
    func inboxMessage(_ l10n: L10n) -> String {
        switch self {
        // A pupils notice with a pupil who reaches no guardian cannot go out from the phone (005 FR-030).
        case .problem(let problem) where problem.code == "pupils_unconfirmed":
            return l10n.t("inbox-publish-pupils-no-recipient")
        case .problem(let problem):
            let title = problem.title.trimmingCharacters(in: .whitespacesAndNewlines)
            return title.isEmpty ? l10n.t("inbox-request-failed") : title
        case .unauthenticated: return l10n.t("problem-unauthenticated")
        case .transport: return l10n.t("inbox-request-failed")
        }
    }
}

// MARK: Layout

/// A screen of the inbox: a heading with a way back for the inbox's own sub-screens, then a scrolling
/// column (Android `InboxPage`). The list itself has no heading: the shell shows the page title.
struct InboxPage<Content: View>: View {
    var title: String?
    var onBack: (() -> Void)?
    /// A pull runs the loads of the screen (028 FR-037); off for a form, whose typing a pull must not touch.
    var pull = true
    @ViewBuilder let content: Content

    @Environment(\.mbTheme) private var theme

    var body: some View {
        VStack(spacing: 0) {
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) { content }
                    .padding(Tokens.Space.s4)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .scrollDismissesKeyboard(.interactively)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .modifier(InboxPull(on: pull))
        .background(theme.colors.bg)
        .navigationTitle(title ?? "")
        .navigationBarTitleDisplayMode(.inline)
    }
}

private struct InboxPull: ViewModifier {
    let on: Bool

    func body(content: Content) -> some View {
        if on { content.mbRefreshScope() } else { content.environment(\.mbRefreshScope, nil) }
    }
}

struct InboxHeading: View {
    let text: String
    @Environment(\.mbTheme) private var theme

    var body: some View {
        Text(verbatim: text)
            .mbText(theme.type.bodyStrong)
            .foregroundStyle(theme.colors.fg)
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityAddTraits(.isHeader)
    }
}

struct InboxText: View {
    let text: String
    @Environment(\.mbTheme) private var theme

    var body: some View {
        Text(verbatim: text)
            .mbText(theme.type.body)
            .foregroundStyle(theme.colors.fg)
            .frame(maxWidth: .infinity, alignment: .leading)
            .fixedSize(horizontal: false, vertical: true)
    }
}

/// A full-width secondary button, the inbox's usual action (Android `InboxButton`).
struct InboxButton: View {
    let title: String
    var enabled = true
    let action: () -> Void

    init(_ title: String, enabled: Bool = true, action: @escaping () -> Void) {
        self.title = title
        self.enabled = enabled
        self.action = action
    }

    var body: some View {
        MbButton(title, variant: .secondary, size: .wide, enabled: enabled, action: action)
    }
}

/// The spinner while a call runs, and its failure with a retry when one is safe.
struct InboxFeedback: View {
    let actions: InboxActions
    var fallback: (() -> Void)?

    @Environment(\.l10n) private var l10n

    var body: some View {
        if actions.busy { MbSpinner().frame(maxWidth: .infinity).padding(.vertical, Tokens.Space.s2) }
        if let error = actions.error {
            MbBanner(
                kind: .error, text: error.inboxMessage(l10n),
                actionLabel: actions.canRetry || fallback != nil ? l10n.t("sync-retry") : nil,
                onAction: { actions.retry(fallback: fallback) }
            )
        }
    }
}

/// "Show more" under a list, when the school has another page.
struct InboxMoreButton<Item: Sendable>: View {
    let pager: InboxPager<Item>
    @Environment(\.l10n) private var l10n

    var body: some View {
        if pager.next != nil {
            InboxButton(l10n.t("inbox-more"), enabled: !pager.actions.busy) { Task { await pager.more() } }
        }
    }
}

/// Loads a value when it appears and draws it, with the failure and a retry (Android `InboxLoad`).
struct InboxLoad<Value: Sendable, Content: View>: View {
    @State private var actions: InboxActions
    @State private var value: Value?
    private let fetch: @MainActor () async throws -> Value
    private let content: (Value, @escaping () -> Void) -> Content

    init(
        env: InboxEnv, fetch: @escaping @MainActor () async throws -> Value,
        @ViewBuilder content: @escaping (Value, @escaping () -> Void) -> Content
    ) {
        _actions = State(initialValue: InboxActions(onFailure: env.onFailure))
        self.fetch = fetch
        self.content = content
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            InboxFeedback(actions: actions, fallback: value == nil ? { reload() } : nil)
            if let value { content(value, reload) }
        }
        .mbLoad(owner: actions) { await load(); return actions.error == nil }
    }

    private func reload() { Task { await load() } }

    private func load() async {
        await actions.perform { [fetch] in value = try await fetch() }
    }
}

/// A sheet over the inbox (028 M06, M07): the screen inside its own bar, with إغلاق.
struct InboxSheetFrame<Content: View>: View {
    let onClose: () -> Void
    @ViewBuilder let content: Content
    @Environment(\.l10n) private var l10n

    var body: some View {
        NavigationStack {
            content
                .toolbar {
                    ToolbarItem(placement: .topBarLeading) {
                        Button(l10n.t("action-close"), action: onClose).accessibilityIdentifier("inbox.sheet-close")
                    }
                }
        }
        .presentationDragIndicator(.visible)
    }
}
