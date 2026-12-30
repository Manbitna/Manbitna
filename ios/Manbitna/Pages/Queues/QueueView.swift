import QuickLook
import SwiftUI

// The queue lists of the data view (046 T014 to T020). Port of Android `followup/QueueScreen.kt`:
// the screen loads, filters, prints and runs the bulk actions; a list only says what a row is.

/// The calls of a queue list, all under the person's membership.
protocol QueueSource: Sendable {
    func page(_ path: String, query: [(String, String)]) async throws(APIError) -> Data
    @discardableResult
    func post(_ path: String, json: Data?) async throws(APIError) -> Data
    /// 061: the one setting the apps replace rather than post.
    func put(_ path: String, json: Data?) async throws(APIError)
}

extension QueueSource {
    func put(_ path: String, json: Data?) async throws(APIError) {}
}

struct LiveQueueSource: QueueSource {
    let api: API
    let membershipId: String

    func put(_ path: String, json: Data?) async throws(APIError) {
        _ = try await api.queueData(.put, path: "/m/\(membershipId)\(path)", json: json)
    }

    func page(_ path: String, query: [(String, String)]) async throws(APIError) -> Data {
        var allowed = CharacterSet.alphanumerics
        allowed.insert(charactersIn: "-._~")
        let pairs = query.map { "\($0.0)=\($0.1.addingPercentEncoding(withAllowedCharacters: allowed) ?? "")" }
        return try await api.queueData(.get, path: "/m/\(membershipId)\(path)?\(pairs.joined(separator: "&"))", json: nil)
    }

    func post(_ path: String, json: Data?) async throws(APIError) -> Data {
        try await api.queueData(.post, path: "/m/\(membershipId)\(path)", json: json)
    }
}

/// What the list's address would say. `view` is always sent, except on a list the server words whole (`firstView` nil).
func queueQuery(_ state: MbDataViewState, firstView: String?, cursor: String? = nil) -> [(String, String)] {
    var query: [(String, String)] = []
    if let view = state.view ?? firstView { query.append(("view", view)) }
    if !state.q.isEmpty { query.append(("q", state.q)) }
    if let sort = state.sort { query.append(("sort", sort)) }
    query += state.filters.sorted { $0.key < $1.key }.map { ($0.key, $0.value) }
    if let cursor { query.append(("cursor", cursor)) }
    return query
}

/// The body of a print or a bulk action: the state and the selection.
func queueSelection(_ state: MbDataViewState, firstView: String?) -> Data? {
    var body: [String: Any] = [
        "view": state.view ?? firstView ?? "", "q": state.q, "filters": state.filters,
        "ids": state.ids.sorted(), "all": state.all,
    ]
    if let sort = state.sort { body["sort"] = sort }
    if !state.title.isEmpty { body["title"] = state.title }
    return try? JSONSerialization.data(withJSONObject: body)
}

struct QueuePage<Item: Decodable & Sendable>: Decodable, Sendable {
    struct Count: Decodable, Sendable { let key: String; let label: String?; let count: Int? }
    struct Choice: Decodable, Sendable { let value: String; let label: String }
    struct Filter: Decodable, Sendable { let name: String; let label: String?; let date: Bool?; let choices: [Choice] }
    /// A line of money, its amount already formatted.
    struct Total: Decodable, Sendable { let label: String; let text: String }

    var items: [Item]
    var views: [Count]?
    var total: Int?
    /// The list stopped at its row limit: `total` reads «200+».
    var truncated: Bool?
    var next_cursor: String?
    var filters: [Filter]?
    /// The search field's label, on a list the server words whole.
    var search: String?
    /// The cover desk's day.
    var date: String?
    var totals: [Total]?

    /// The figure of a tab (028 FR-039): a tab the answer leaves out holds nothing.
    func count(of view: String) -> Int { views?.first { $0.key == view }?.count ?? 0 }

    /// Dates as the generated clients read them: the school sends RFC 3339 text (030 FR-005).
    static func decode(_ data: Data) throws -> Self {
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .custom { d in try LenientISO8601().decode(d.singleValueContainer().decode(String.self)) }
        return try decoder.decode(Self.self, from: data)
    }
}

struct QueueView<Item: Decodable & Sendable>: View {
    let source: any QueueSource
    let path: String
    /// Where the print is posted, when not under `path`.
    var printPath: String?
    /// `(key, label)`; the first is the default. Nil takes the views, filters and search the server names.
    let views: [(String, String)]?
    var filters: [(String, String)] = []
    var searchLabel: String?
    let emptyText: String
    let printName: String
    /// `(path suffix, button)`.
    var bulk: [(String, MbDataAction)] = []
    var onOpen: ((Item) -> Void)?
    /// The filters the list opens with.
    var start: [String: String] = [:]
    /// The view the list opens on, when it is not the default.
    var startView: String?
    /// Filters the page around the list chooses: sent and printed with it, never shown as its own.
    var fixed: [String: String] = [:]
    var onState: (MbDataViewState) -> Void = { _ in }
    /// What scrolls above the card; it gets the answer once read.
    var header: (QueuePage<Item>?) -> AnyView? = { _ in nil }
    /// Run on a pull, besides loading the list.
    var onRefresh: () async -> Void = {}
    /// A change of it reads the list again.
    var refresh = 0
    /// A bulk action that asks first: it gets the chosen items and calls `done` once it has acted.
    var confirmBulk: (MbDataAction, ([Item], _ done: @escaping () -> Void) -> Void)?
    /// The row of an item; `run` performs a change and loads the list again.
    let row: (Item, @escaping (@escaping @MainActor () async throws -> Void) -> Void) -> (id: String, row: MbDataRow)

    @State private var changed: MbDataViewState?
    private var state: MbDataViewState {
        get { changed ?? MbDataViewState(view: startView, filters: start) }
        nonmutating set {
            changed = newValue
            onState(newValue)
        }
    }
    /// What the school is asked: the state with the page's own filters.
    private var asked: MbDataViewState {
        var asked = state
        asked.filters.merge(fixed) { _, page in page }
        return asked
    }
    @State private var page: QueuePage<Item>?
    @State private var failed = false
    @State private var actionFailed = false
    @State private var more = false
    @State private var attempt = 0
    @State private var document: URL? { didSet { PrintedPDF.discard(oldValue) } }

    private var first: String? { views.map { $0.first?.0 ?? "" } }
    private var query: [(String, String)] { queueQuery(asked, firstView: first) }

    private var tabs: [MbViewTab] {
        guard let views else { return page?.views?.map { MbViewTab(key: $0.key, label: $0.label ?? "", count: $0.count) } ?? [] }
        return views.map { key, label in MbViewTab(key: key, label: label, count: page?.count(of: key)) }
    }

    private var shownFilters: [MbDataFilter] {
        func options(_ choices: [QueuePage<Item>.Choice]?) -> [MbOption] { choices?.map { MbOption(id: $0.value, label: $0.label) } ?? [] }
        guard views != nil else {
            return page?.filters?.map {
                MbDataFilter(name: $0.name, label: $0.label ?? "", choices: options($0.choices), date: $0.date == true)
            } ?? []
        }
        return filters.map { name, label in
            MbDataFilter(
                name: name, label: label, choices: options(page?.filters?.first { $0.name == name }?.choices),
                date: ["date", "from", "to"].contains(name)
            )
        }
    }

    @Environment(\.l10n) private var l10n

    var body: some View {
        let items = page?.items ?? []
        let rows = items.map { row($0, run) }
        VStack(spacing: 0) {
            if actionFailed {
                MbBanner(kind: .error, text: l10n.t("mobile-data-view-failed"), onClose: { actionFailed = false })
                    .padding(.horizontal, Tokens.Space.s4)
                    .padding(.vertical, Tokens.Space.s2)
            }
            MbDataView(
            state: Binding(get: { state }, set: { state = $0 }), rows: rows.map(\.row), total: page?.total ?? 0, emptyText: emptyText,
            views: tabs,
            searchLabel: views == nil ? page?.search : searchLabel,
            filters: shownFilters,
            phase: failed ? .failed : (page == nil ? .loading : .ready),
            onRetry: { attempt += 1 },
            loadingMore: more,
            onLoadMore: loadMore,
            onOpen: onOpen.map { open in
                { row in if let index = rows.firstIndex(where: { $0.id == row.id }) { open(items[index]) } }
            },
            bulk: bulkActions(items, rows.map(\.id)),
            totals: page?.totals.flatMap { totals in
                totals.isEmpty ? nil : totals.map { "\($0.label) \u{2068}\($0.text)\u{2069}" }.joined(separator: " · ")
            },
            cut: page?.truncated == true,
            printTitle: printName,
            onPrint: { printed in
                var asked = asked
                (asked.ids, asked.all, asked.title) = (printed.ids, printed.all, printed.title)
                run {
                    let pdf = try await source.post(printPath ?? "\(path)/print", json: queueSelection(asked, firstView: first))
                    document = try PrintedPDF.write(pdf, name: printName)
                }
            },
            header: { header(page) }
        )
        }
        .quickLookPreview($document)
        .task(id: query.map { "\($0.0)=\($0.1)" }.joined(separator: "&") + "#\(attempt)#\(refresh)") {
            // Typing settles before the list is asked again.
            if !state.q.isEmpty { try? await Task.sleep(for: .milliseconds(250)) }
            if !Task.isCancelled { await load() }
        }
        .refreshable {
            await onRefresh()
            await load()
        }
    }

    private func bulkActions(_ items: [Item], _ ids: [String]) -> [MbDataAction] {
        var actions = bulk.map { suffix, action in
            var action = action
            action.action = {
                run {
                    try await source.post("\(path)/\(suffix)", json: queueSelection(asked, firstView: first))
                    state = state.leaveSelection()
                }
            }
            return action
        }
        if var (action, ask) = confirmBulk {
            action.action = {
                let chosen = zip(items, ids).filter { state.all || state.ids.contains($0.1) }.map(\.0)
                ask(chosen) {
                    state = state.leaveSelection()
                    attempt += 1
                }
            }
            actions.append(action)
        }
        return actions
    }

    private func fetch(_ query: [(String, String)]) async throws -> QueuePage<Item> {
        try .decode(try await source.page(path, query: query))
    }

    private func load() async {
        failed = false
        do { page = try await fetch(query) } catch { if !Task.isCancelled { failed = true } }
    }

    private func loadMore() {
        guard !more, let next = page?.next_cursor else { return }
        more = true
        Task {
            defer { more = false }
            do {
                var found = try await fetch(queueQuery(asked, firstView: first, cursor: next))
                found.items = (page?.items ?? []) + found.items
                page = found
            } catch {
                failed = true
            }
        }
    }

    private func run(_ change: @escaping @MainActor () async throws -> Void) {
        actionFailed = false
        Task {
            do {
                try await change()
                attempt += 1
            } catch {
                actionFailed = true
            }
        }
    }
}

/// A row the server words whole (046, openapi `ListRows`).
struct WordedRow: Decodable, Sendable {
    let id: String
    let title: String
    let second: String?
    let day: String?
    let chip_kind: String?
    let chip_label: String?

    var row: MbDataRow {
        MbDataRow(
            id: id, title: title, second: second ?? "",
            chip: chip_label.map { MbDataChip(kind: MbStatusKind(wire: chip_kind), label: $0) }, day: day
        )
    }
}

/// A list the server words whole: its rows, views, filters and search come with the answer. Port of Android `RowsScreen`.
struct RowsView: View {
    let source: any QueueSource
    /// Under `/lists/`.
    let path: String
    let printPath: String
    let title: String
    let emptyText: String
    var startView: String?
    var fixed: [String: String] = [:]
    var refresh = 0
    var header: AnyView?
    var onRefresh: () async -> Void = {}
    var onState: (MbDataViewState) -> Void = { _ in }
    /// Nil when rows do not open.
    var onOpen: ((String) -> Void)?

    @Environment(\.mbTheme) private var theme

    var body: some View {
        QueueView<WordedRow>(
            source: source, path: "/lists/\(path)", printPath: printPath, views: nil, emptyText: emptyText, printName: title,
            onOpen: onOpen.map { open in { open($0.id) } },
            startView: startView, fixed: fixed, onState: onState,
            header: { _ in header }, onRefresh: onRefresh, refresh: refresh,
            row: { item, _ in (item.id, item.row) }
        )
        .background(theme.colors.bg)
    }
}

/// A list the app already holds whole (046): a settings list, or one that works offline. `printPath` prints the chosen
/// rows, or all. The page around it loads the rows. Port of Android `LocalRows`.
struct LocalRowsView<Header: View>: View {
    let source: any QueueSource
    let printPath: String
    let title: String
    let emptyText: String
    let rows: [MbDataRow]
    var phase = MbDataPhase.ready
    var onRetry: () -> Void = {}
    var views: [MbViewTab] = []
    @Binding var state: MbDataViewState
    var onOpen: ((String) -> Void)?
    @ViewBuilder var header: () -> Header

    @State private var printFailed = false
    @State private var document: URL? { didSet { PrintedPDF.discard(oldValue) } }
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        MbDataView(
            state: $state, rows: rows, total: rows.count, emptyText: emptyText, views: views, phase: phase, onRetry: onRetry,
            onOpen: onOpen.map { open in { open($0.id) } }, bulk: [], printTitle: title, onPrint: { printed in Task { await printRows(printed) } },
            header: {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    header()
                    if printFailed {
                        MbBanner(kind: .error, text: l10n.t("mobile-data-view-failed"), onClose: { printFailed = false })
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.vertical, Tokens.Space.s3)
            }
        )
        .background(theme.colors.bg)
        .quickLookPreview($document)
    }

    private func printRows(_ printed: MbDataViewState) async {
        printFailed = false
        do {
            let pdf = try await source.post(printPath, json: queueSelection(printed, firstView: views.first?.key))
            document = try PrintedPDF.write(pdf, name: title)
        } catch {
            printFailed = true
        }
    }
}
