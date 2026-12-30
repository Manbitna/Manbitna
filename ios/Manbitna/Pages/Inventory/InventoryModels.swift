import Foundation
import Inventory021

typealias InvWire = Inventory021.Components.Schemas

/// 021 on the phone (parity I01 to I04; 017 FR-039): the numbered list, one item with its history, the add
/// sheet and change, move, retire and restore. Office only; the school checks every write again.
protocol InventoryService: Sendable {
    /// The numbered list on the data view (046): `view`, `q` (a number), `room` (`none` or an id), `type`.
    func list(_ query: [String: String], cursor: String?) async throws(APIError) -> MbDataPage<InvWire.Item>
    func printList(_ state: MbDataViewState) async throws(APIError) -> Data
    func options() async throws(APIError) -> (next: Int, types: [String], rooms: [InvWire.Room])
    func item(_ id: String) async throws(APIError) -> (item: InvWire.Item, history: [InvWire.HistoryEntry])
    func add(_ new: InvWire.NewItems) async throws(APIError) -> Int
    func save(_ id: String, _ fields: InvWire.ItemFields) async throws(APIError) -> InvWire.Item
    func retire(_ id: String, reason: String) async throws(APIError) -> InvWire.Item
    func restore(_ id: String, reason: String) async throws(APIError) -> InvWire.Item
    /// 021 FR-013: changes the items `state` selects, all or none; returns how many changed.
    func change(_ change: InventoryChange, _ state: MbDataViewState) async throws(APIError) -> Int
}

/// What a selection of items goes through.
enum InventoryChange: Equatable, Sendable {
    /// `roomId` nil takes the items out of their room.
    case move(roomId: String?)
    case condition(repair: Bool)
    case retire(reason: String)

    /// The body of `POST /inventory/bulk`: the ids, or every result of the list's state.
    func body(_ state: MbDataViewState) -> InvWire.InventoryBulk {
        var body = InvWire.InventoryBulk(
            change: .move, ids: state.all ? nil : Array(state.ids), all: state.all, view: state.view.flatMap { .init(rawValue: $0) },
            q: state.q.isEmpty ? nil : state.q, filters: .init(additionalProperties: state.filters)
        )
        switch self {
        case .move(let roomId): body.roomId = roomId
        case .condition(let repair): (body.change, body.condition) = (.condition, repair ? .repair : .good)
        case .retire(let reason): (body.change, body.reason) = (.retire, reason)
        }
        return body
    }
}

struct LiveInventoryService: InventoryService {
    let client: Inventory021.Client
    let membershipId: String

    func list(_ q: [String: String], cursor: String?) async throws(APIError) -> MbDataPage<InvWire.Item> {
        let (client, id) = (client, membershipId)
        let room = q["room"]
        let page = try await API.run {
            try await client.listInventory(
                path: .init(membershipId: id),
                query: .init(
                    number: q["q"].flatMap { Int($0) }, roomId: room == "none" ? nil : room, noRoom: room == "none" ? true : nil,
                    _type: q["type"], cursor: cursor, view: q["view"].flatMap { .init(rawValue: $0) }
                )
            ).ok.body.json
        }
        return MbDataPage(
            items: page.items, nextCursor: page.nextCursor, views: (page.views ?? []).map { ($0.key, $0.count) }, total: page.total
        )
    }

    func printList(_ state: MbDataViewState) async throws(APIError) -> Data {
        let (client, id) = (client, membershipId)
        let body = InvWire.ListPrint(
            view: state.view, q: state.q.isEmpty ? nil : state.q, sort: state.sort,
            title: state.title.isEmpty ? nil : state.title,
            filters: .init(additionalProperties: state.filters), ids: Array(state.ids), all: state.all
        )
        return try await API.run {
            let pdf = try await client.printInventory(path: .init(membershipId: id), body: .json(body)).ok.body.pdf
            return try await Data(collecting: pdf, upTo: 16 << 20)
        }
    }

    func options() async throws(APIError) -> (next: Int, types: [String], rooms: [InvWire.Room]) {
        let (client, id) = (client, membershipId)
        let body = try await API.run { try await client.getInventoryOptions(path: .init(membershipId: id)).ok.body.json }
        return (body.nextNumber, body.types, body.rooms)
    }

    func item(_ itemId: String) async throws(APIError) -> (item: InvWire.Item, history: [InvWire.HistoryEntry]) {
        let (client, id) = (client, membershipId)
        let body = try await API.run { try await client.getInventoryItem(path: .init(membershipId: id, itemId: itemId)).ok.body.json }
        return (body.item, body.history)
    }

    func add(_ new: InvWire.NewItems) async throws(APIError) -> Int {
        let (client, id) = (client, membershipId)
        return try await API.run { try await client.addInventoryItems(path: .init(membershipId: id), body: .json(new)).created.body.json.quantity }
    }

    func save(_ itemId: String, _ fields: InvWire.ItemFields) async throws(APIError) -> InvWire.Item {
        let (client, id) = (client, membershipId)
        return try await API.run { try await client.updateInventoryItem(path: .init(membershipId: id, itemId: itemId), body: .json(fields)).ok.body.json }
    }

    func retire(_ itemId: String, reason: String) async throws(APIError) -> InvWire.Item {
        let (client, id) = (client, membershipId)
        return try await API.run { try await client.retireInventoryItem(path: .init(membershipId: id, itemId: itemId), body: .json(.init(reason: reason))).ok.body.json }
    }

    func restore(_ itemId: String, reason: String) async throws(APIError) -> InvWire.Item {
        let (client, id) = (client, membershipId)
        return try await API.run { try await client.restoreInventoryItem(path: .init(membershipId: id, itemId: itemId), body: .json(.init(reason: reason))).ok.body.json }
    }
}

extension LiveInventoryService {
    func change(_ change: InventoryChange, _ state: MbDataViewState) async throws(APIError) -> Int {
        let (client, id) = (client, membershipId)
        return try await API.run { try await client.changeInventoryItems(path: .init(membershipId: id), body: .json(change.body(state))).ok.body.json.changed }
    }
}

/// A form value turned into the request, with the checks the school repeats (so a mistake is caught before the call).
enum InventoryForm {
    static let numberRange = 1...999_999
    static let quantityRange = 1...50

    static func number(_ text: String) -> Int?? {
        let t = text.trimmingCharacters(in: .whitespaces)
        if t.isEmpty { return .some(nil) }
        guard let n = Int(t), numberRange.contains(n) else { return nil }
        return .some(n)
    }

    static func quantity(_ text: String) -> Int? {
        let t = text.trimmingCharacters(in: .whitespaces)
        if t.isEmpty { return 1 }
        guard let n = Int(t), quantityRange.contains(n) else { return nil }
        return n
    }

    static func validReason(_ text: String) -> Bool { (3...200).contains(text.trimmingCharacters(in: .whitespacesAndNewlines).count) }
}

@MainActor @Observable
final class InventoryListModel {
    private(set) var rooms: [InvWire.Room] = []
    private(set) var types: [String] = []

    /// The list on the data view (046).
    @ObservationIgnored let data: MbDataList<InvWire.Item>
    let service: any InventoryService

    init(service: any InventoryService) {
        self.service = service
        data = MbDataList { query, cursor in try await service.list(query, cursor: cursor) }
    }

    /// The filter choices; without them the list still reads.
    func loadOptions() async {
        if let options = try? await service.options() { (rooms, types) = (options.rooms, options.types) }
    }
}
