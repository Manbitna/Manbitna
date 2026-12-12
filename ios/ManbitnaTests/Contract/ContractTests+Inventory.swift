import Foundation
import Testing
@testable import Manbitna

/// 021 FR-010 (T-inventory): the office reads, adds, changes and retires items; a teacher is refused.
extension ContractTests {
    @Test func directorRunsTheInventoryRoundTrip() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let service = LiveInventoryService(client: director.api.inventory, membershipId: director.membershipId)
        let options = try await read("getInventoryOptions") { try await service.options() }
        let added = try await read("addInventoryItems") {
            try await service.add(.init(number: options.next, quantity: 1, _type: "contract-test", roomId: nil, condition: .good, note: nil))
        }
        #expect(added == 1)
        let page = try await read("listInventory") { try await service.list(retired: false, number: options.next, cursor: nil) }
        let item = try #require(page.items.first)
        let saved = try await read("updateInventoryItem") {
            try await service.save(item.id, .init(number: item.number, _type: "contract-test", roomId: nil, condition: .repair, note: "x"))
        }
        #expect(saved.condition == .repair)
        let retired = try await read("retireInventoryItem") { try await service.retire(item.id, reason: "contract test") }
        #expect(retired.retired)
        let restored = try await read("restoreInventoryItem") { try await service.restore(item.id, reason: "contract test") }
        #expect(!restored.retired)
        let detail = try await read("getInventoryItem") { try await service.item(item.id) }
        #expect(detail.history.count >= 3)
        _ = try? await service.retire(item.id, reason: "cleanup")
    }

    @Test func teacherIsRefusedTheInventory() async throws {
        let teacher = try await ContractHarness.shared.demo(.teacher)
        let service = LiveInventoryService(client: teacher.api.inventory, membershipId: teacher.membershipId)
        do { _ = try await service.options(); Issue.record("a teacher read the inventory") } catch {
            if case .problem(let problem) = error { #expect(problem.status == 403) } else { Issue.record("not a 403: \(error)") }
        }
    }
}
