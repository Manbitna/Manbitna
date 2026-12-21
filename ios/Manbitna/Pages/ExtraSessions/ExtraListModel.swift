import Foundation
import Observation

/// The direction's «الحصص الإضافية» (039 FR-019 to FR-024): a period, one optional filter, the week summary, and
/// one session's details in a sheet. Seen is per member: marking clears only this person's "new" state.
@MainActor @Observable
final class ExtraListModel {
    private(set) var page: Extra.Page?
    private(set) var detail: Extra.Detail?
    private(set) var failure: APIError?
    private(set) var loading = false
    private(set) var notice: String?
    var period = Extra.Period.week
    /// nil: every session of the period («الكل»).
    var filter: Extra.Filter?
    /// The session whose sheet is open.
    var openId: String?

    private let service: any ExtraSessionsService

    init(service: any ExtraSessionsService, openId: String? = nil) {
        self.service = service
        self.openId = openId
    }

    var loadKey: String { "\(period.rawValue)|\(filter?.rawValue ?? "")" }
    var hasUnseen: Bool { page?.items.contains { $0.seen == false } ?? false }

    func load() async {
        loading = true
        failure = nil
        defer { loading = false }
        do throws(APIError) {
            page = try await service.list(period: period, filter: filter)
        } catch {
            if !Task.isCancelled { failure = error }
        }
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
            await load()
            if openId == id { await open(id) }
        } catch {
            failure = error
        }
    }

    func markAllSeen() async {
        do throws(APIError) {
            try await service.markAllSeen()
            await load()
        } catch {
            failure = error
        }
    }

    func cancel(_ id: String, reason: String) async -> Bool {
        do throws(APIError) {
            let trimmed = reason.schedTrimmed
            _ = try await service.cancel(id: id, reason: trimmed.isEmpty ? nil : trimmed)
            notice = "extra-cancelled-banner"
            await load()
            if openId == id { await open(id) }
            return true
        } catch {
            failure = error
            return false
        }
    }

    func clearFailure() { failure = nil }
    func clearNotice() { notice = nil }
}
