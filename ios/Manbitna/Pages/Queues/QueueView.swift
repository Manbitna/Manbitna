import QuickLook
import SwiftUI

// The queue lists of the data view (046 T014 to T020). Port of Android `followup/QueueScreen.kt`:
// the screen loads, filters, prints and runs the bulk actions; a list only says what a row is.

/// The calls of a queue list, all under the person's membership.
protocol QueueSource: Sendable {
    func page(_ path: String, query: [(String, String)]) async throws(APIError) -> Data
    @discardableResult
    func post(_ path: String, json: Data?) async throws(APIError) -> Data
}

struct LiveQueueSource: QueueSource {
    let api: API
    let membershipId: String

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

/// What the list's address would say. `view` is always sent: it asks for the data view.
func queueQuery(_ state: MbDataViewState, firstView: String, cursor: String? = nil) -> [(String, String)] {
    var query = [("view", state.view ?? firstView)]
    if !state.q.isEmpty { query.append(("q", state.q)) }
    if let sort = state.sort { query.append(("sort", sort)) }
    query += state.filters.sorted { $0.key < $1.key }.map { ($0.key, $0.value) }
    if let cursor { query.append(("cursor", cursor)) }
    return query
}

/// The body of a print or a bulk action: the state and the selection.
func queueSelection(_ state: MbDataViewState, firstView: String) -> Data? {
    var body: [String: Any] = [
        "view": state.view ?? firstView, "q": state.q, "filters": state.filters,
        "ids": state.ids.sorted(), "all": state.all,
    ]
    if let sort = state.sort { body["sort"] = sort }
    return try? JSONSerialization.data(withJSONObject: body)
}

struct QueuePage<Item: Decodable & Sendable>: Decodable, Sendable {
    struct Count: Decodable, Sendable { let key: String; let count: Int }
    struct Choice: Decodable, Sendable { let value: String; let label: String }
    struct Filter: Decodable, Sendable { let name: String; let choices: [Choice] }
    /// A line of money, its amount already formatted.
    struct Total: Decodable, Sendable { let label: String; let text: String }

    var items: [Item]
    var views: [Count]?
    var total: Int?
    /// The list stopped at its row limit: `total` reads «200+».
    var truncated: Bool?
    var next_cursor: String?
    var filters: [Filter]?
    /// The cover desk's day.
    var date: String?
    var totals: [Total]?
}

struct QueueView<Item: Decodable & Sendable>: View {
    let source: any QueueSource
    let path: String
    /// Where the print is posted, when not under `path`.
    var printPath: String?
    /// `(key, label)`; the first is the default.
    let views: [(String, String)]
    let filters: [(String, String)]
    var searchLabel: String?
    let emptyText: String
    let printName: String
    /// `(path suffix, button)`.
    var bulk: [(String, MbDataAction)] = []
    var onOpen: ((Item) -> Void)?
    /// The filters the list opens with.
    var start: [String: String] = [:]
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
        get { changed ?? MbDataViewState(filters: start) }
        nonmutating set { changed = newValue }
    }
    @State private var page: QueuePage<Item>?
    @State private var failed = false
    @State private var more = false
    @State private var attempt = 0
    @State private var document: URL? { didSet { PrintedPDF.discard(oldValue) } }

    private var first: String { views.first?.0 ?? "" }
    private var query: [(String, String)] { queueQuery(state, firstView: first) }

    var body: some View {
        let items = page?.items ?? []
        let rows = items.map { row($0, run) }
        MbDataView(
            state: Binding(get: { state }, set: { state = $0 }), rows: rows.map(\.row), total: page?.total ?? 0, emptyText: emptyText,
            views: views.map { key, label in
                MbViewTab(key: key, label: label, count: page?.views?.first { $0.key == key }?.count ?? 0)
            },
            searchLabel: searchLabel,
            filters: filters.map { name, label in
                MbDataFilter(
                    name: name, label: label,
                    choices: page?.filters?.first { $0.name == name }?.choices.map { MbOption(id: $0.value, label: $0.label) } ?? [],
                    date: ["date", "from", "to"].contains(name)
                )
            },
            phase: failed ? .failed : (page == nil ? .loading : .ready),
            onRetry: { attempt += 1 },
            loadingMore: more,
            onLoadMore: loadMore,
            onOpen: onOpen.map { open in
                { row in if let index = rows.firstIndex(where: { $0.id == row.id }) { open(items[index]) } }
            },
            bulk: bulkActions(items, rows.map(\.id)),
            totals: page?.totals.flatMap { totals in
                totals.isEmpty ? nil : totals.map { "\($0.label) \(mbLtr($0.text))" }.joined(separator: " · ")
            },
            cut: page?.truncated == true,
            onPrint: {
                run {
                    let pdf = try await source.post(printPath ?? "\(path)/print", json: queueSelection(state, firstView: first))
                    document = try PrintedPDF.write(pdf, name: printName)
                }
            },
            header: { header(page) }
        )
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
                    try await source.post("\(path)/\(suffix)", json: queueSelection(state, firstView: first))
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
        try JSONDecoder().decode(QueuePage<Item>.self, from: try await source.page(path, query: query))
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
                var found = try await fetch(queueQuery(state, firstView: first, cursor: next))
                found.items = (page?.items ?? []) + found.items
                page = found
            } catch {
                failed = true
            }
        }
    }

    private func run(_ change: @escaping @MainActor () async throws -> Void) {
        Task {
            do {
                try await change()
                attempt += 1
            } catch {
                failed = true
            }
        }
    }
}
