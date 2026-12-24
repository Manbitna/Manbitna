import Foundation
import Observation

/// The direction's «الحصص الإضافية» (039 FR-019 to FR-024): one session's details in a sheet, and «seen».
/// Seen is per member: marking clears only this person's "new" state.
@MainActor @Observable
final class ExtraListModel {
    private(set) var detail: Extra.Detail?
    private(set) var failure: APIError?
    private(set) var notice: String?
    /// The session whose sheet is open.
    var openId: String?
    /// Moves when something was marked, so the list reads again.
    private(set) var changes = 0

    private let service: any ExtraSessionsService

    init(service: any ExtraSessionsService, openId: String? = nil) {
        self.service = service
        self.openId = openId
    }

    func open(_ id: String) async {
        openId = id
        detail = nil
        do throws(APIError) {
            let loaded = try await service.detail(id: id)
            if openId == id { detail = loaded }
        } catch {
            if !Task.isCancelled { failure = error }
        }
    }

    func close() {
        openId = nil
        detail = nil
    }

    func markSeen(_ id: String) async {
        do throws(APIError) {
            try await service.markSeen(id: id)
            changes += 1
            if openId == id { await open(id) }
        } catch {
            failure = error
        }
    }

    func markAllSeen() async {
        do throws(APIError) {
            try await service.markAllSeen()
            changes += 1
        } catch {
            failure = error
        }
    }

    func clearFailure() { failure = nil }
    func clearNotice() { notice = nil }
}
