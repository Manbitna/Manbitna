import Observation
import QuickLook
import SwiftUI


/// One page of a list, with the count of each view in the server's order.
struct MbDataPage<Item: Sendable>: Sendable {
    var items: [Item] = []
    var nextCursor: String?
    var views: [(key: String, count: Int)] = []
    var total = 0
}

extension MbDataViewState {
    /// The address parameters of the state (046 contracts).
    var queryItems: [String: String] {
        var out = filters
        if let view { out["view"] = view }
        let text = q.trimmingCharacters(in: .whitespacesAndNewlines)
        if !text.isEmpty { out["q"] = text }
        if let sort { out["sort"] = sort }
        return out
    }
}

/// What a list screen holds: its state and the loaded rows (port of Android `DataList`).
@Observable @MainActor
final class MbDataList<Item: Sendable> {
    typealias Fetch = @MainActor (_ query: [String: String], _ cursor: String?) async throws -> MbDataPage<Item>

    var state = MbDataViewState()
    private(set) var page = MbDataPage<Item>()
    private(set) var phase = MbDataPhase.loading
    private(set) var loadingMore = false
    private(set) var error: Error?
    private var shown: [String: String]?
    private let fetch: Fetch

    init(fetch: @escaping Fetch) { self.fetch = fetch }

    /// Loads the first page of the current state; an answer for an older state is dropped.
    @discardableResult func load() async -> Bool {
        let asked = state.queryItems
        if asked != shown { phase = .loading }
        do {
            let next = try await fetch(asked, nil)
            guard !Task.isCancelled, asked == state.queryItems else { return false }
            (page, shown, phase, error) = (next, asked, .ready, nil)
            return true
        } catch {
            guard !Task.isCancelled, asked == state.queryItems else { return false }
            self.error = error
            if asked != shown { phase = .failed }
            return false
        }
    }

    func more() async {
        let asked = state.queryItems
        guard let cursor = page.nextCursor, !loadingMore, asked == shown else { return }
        loadingMore = true
        defer { loadingMore = false }
        // The button stays for another try after a failure.
        guard let next = try? await fetch(asked, cursor), asked == shown else { return }
        page.items += next.items
        page.nextCursor = next.nextCursor
    }

    /// How many results `draft` would give, for the filter sheet.
    func count(of draft: MbDataViewState) async -> Int? { try? await fetch(draft.queryItems, nil).total }
}

/// An `MbDataList` drawn by `MbDataView`: loads on a state change, prints the selection or the results.
struct MbDataListView<Item: Sendable>: View {
    @Bindable var list: MbDataList<Item>
    let rows: [MbDataRow]
    let emptyText: String
    var emptyAction: MbDataAction?
    var views: [MbViewTab] = []
    var searchLabel: String?
    var filters: [MbDataFilter] = []
    var onOpen: ((MbDataRow) -> Void)?
    var bulk: [MbDataAction] = []
    var fields: [MbColumn] = []
    var choiceList = ""
    /// A failed load reaches the app as well, so a `401` ends the session.
    var onFailure: (Error) -> Void = { _ in }
    let title: String
    let document: @MainActor (MbDataViewState) async throws(APIError) -> Data

    @State private var printing = DirectoryPrintModel()
    @State private var draft: MbDataViewState?
    @State private var draftCount: Int?

    var body: some View {
        MbDataView(
            state: $list.state, rows: rows, total: list.page.total, emptyText: emptyText, emptyAction: emptyAction, views: views,
            searchLabel: searchLabel, filters: filters, phase: list.phase, onRetry: { Task { await list.load() } },
            loadingMore: list.loadingMore, onLoadMore: { Task { await list.more() } }, onOpen: onOpen, bulk: bulk,
            draftCount: draftCount, onDraftChange: { draft = $0 },
            fields: fields, choiceList: choiceList,
            printTitle: title,
            onPrint: { state in
                Task { await printing.run(ListPrint { [document] () async throws(APIError) -> Data in try await document(state) }, title: title) }
            }
        )
        .mbLoad(id: list.state.queryItems, owner: list) {
            if !list.state.q.isEmpty { try? await Task.sleep(for: .milliseconds(300)) }
            guard !Task.isCancelled else { return false }
            let loaded = await list.load()
            if !loaded, let error = list.error, !Task.isCancelled { onFailure(error) }
            return loaded
        }
        .task(id: draft) {
            draftCount = nil
            if let draft { draftCount = await list.count(of: draft) }
        }
        .onChange(of: printing.failure) { _, failure in if let failure { onFailure(failure) } }
        .quickLookPreview($printing.document)
    }
}

/// A print whose request the list builds.
struct ListPrint: DirectoryPrinting {
    let fetch: @MainActor @Sendable () async throws(APIError) -> Data

    init(fetch: @escaping @MainActor @Sendable () async throws(APIError) -> Data) { self.fetch = fetch }

    func document() async throws(APIError) -> Data { try await fetch() }
}
