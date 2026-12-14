import Foundation
import Observation

/// What a saved staff change tells the person (Fluent `staff-notice-*`).
enum StaffNotice: Equatable {
    case added
    case availabilitySaved
    /// The work ended; how many later sessions now need a teacher.
    case ended(sessionsNeedingTeacher: Int)
}

/// Port of Android `StaffViewModel`: the directory with an Arabic search, one record, the weekly
/// availability draft, and ending a stint. The phone is shown only when the school returned it.
@Observable @MainActor
final class StaffModel: Failing {
    var loading = false
    var failure: APIError?
    private(set) var directory: [Sched.StaffMember] = []
    private(set) var detail: Sched.StaffRecord?
    private(set) var draftAvailability: [Sched.Window] = []
    private(set) var notice: StaffNotice?
    /// The directory has been asked for at least once, so "no staff" is an answer and not a wait.
    private(set) var answered = false
    private(set) var query = ""

    let directoryFilter: Sched.StaffDirectory?
    @ObservationIgnored private let service: any StaffService

    init(service: any StaffService, directory: Sched.StaffDirectory? = nil) {
        self.service = service
        self.directoryFilter = directory
    }

    var showPhoneBlock: Bool { detail?.phone != nil }

    func clearNotice() { notice = nil }

    func search(_ text: String? = nil) async {
        if let text { query = text }
        let requested = query
        let trimmed = requested.trimmingCharacters(in: .whitespacesAndNewlines)
        if await attempt({
            let found = try await service.listStaff(query: trimmed.isEmpty ? nil : trimmed, kind: nil, directory: directoryFilter)
            guard !Task.isCancelled, requested == query else { return }
            directory = found
        }) {
            answered = true
        }
    }

    func loadDetail(id: String) async {
        await attempt {
            let loaded = try await service.staff(id: id)
            detail = loaded
            draftAvailability = loaded.availability
        }
    }

    func loadMyRecord() async {
        await attempt {
            let loaded = try await service.myStaff()
            detail = loaded
            draftAvailability = loaded.availability
        }
    }

    /// The id of the staff member created, nil when the school refused (the failure says why).
    func create(nameAr: String, kind: String, title: String?, startsOn: String, endsOn: String?, photo: String? = nil) async -> String? {
        var created: Sched.StaffRecord?
        let ok = await attempt {
            let record = try await service.createStaff(nameAr: nameAr, kind: kind, title: title, startsOn: startsOn, endsOn: endsOn, teaching: directoryFilter == .teachers, photo: photo)
            created = record
            detail = record
            draftAvailability = record.availability
            directory = try await service.listStaff(query: query.isEmpty ? nil : query, kind: nil, directory: directoryFilter)
        }
        if ok { notice = .added }
        return ok ? created?.id : nil
    }

    func addWindow(_ window: Sched.Window) {
        draftAvailability.append(window)
        notice = nil
    }

    func removeWindow(at index: Int) {
        guard draftAvailability.indices.contains(index) else { return }
        draftAvailability.remove(at: index)
        notice = nil
    }

    /// Sends the whole weekly availability (`PUT /staff/{id}/availability`).
    @discardableResult
    func saveAvailability() async -> Bool {
        guard let id = detail?.id else { return false }
        let ok = await attempt {
            let saved = try await service.replaceAvailability(id: id, windows: draftAvailability)
            draftAvailability = saved
            detail?.availability = saved
        }
        if ok { notice = .availabilitySaved }
        return ok
    }

    @discardableResult
    func endStint(effectiveOn: String, reason: String) async -> Bool {
        guard let id = detail?.id else { return false }
        let ok = await attempt {
            let result = try await service.endStaff(id: id, effectiveOn: effectiveOn, reason: reason)
            detail = result.staff
            draftAvailability = result.staff.availability
            notice = .ended(sessionsNeedingTeacher: result.futureSessionsNeedingTeacher)
            directory = try await service.listStaff(query: query.isEmpty ? nil : query, kind: nil, directory: directoryFilter)
        }
        return ok
    }
}
