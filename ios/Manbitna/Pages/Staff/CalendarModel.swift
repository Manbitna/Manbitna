import Foundation
import Observation

/// Port of Android `CalendarViewModel`: academic years and terms, holidays and closures (drafts until
/// published from the changes page), programmes and rooms.
@Observable @MainActor
final class CalendarModel: Failing {
    enum Notice: Equatable {
        case yearAdded, termAdded, exceptionDrafted, programmeAdded, roomAdded, roomArchived
    }

    var loading = false
    var failure: APIError?
    private(set) var years: [Sched.Year] = []
    private(set) var exceptions: [Sched.Exception] = []
    private(set) var programmes: [Sched.Programme] = []
    private(set) var rooms: [Sched.Room] = []
    /// The active campuses; empty for a role that may not read them.
    private(set) var campuses: [Sched.Ref] = []
    private(set) var answered = false
    private(set) var notice: Notice?

    @ObservationIgnored private let service: any CalendarService

    init(service: any CalendarService) {
        self.service = service
    }

    func clearFailure() { failure = nil }
    func clearNotice() { notice = nil }

    func loadAll() async {
        let ok = await attempt {
            years = try await service.years()
            exceptions = try await service.exceptions()
            programmes = try await service.programmes()
            rooms = try await service.rooms()
        }
        campuses = await service.campuses()
        if ok { answered = true }
    }

    @discardableResult
    func createYear(label: String, startsOn: String, endsOn: String) async -> Bool {
        await change(.yearAdded) {
            try await service.createYear(label: label, startsOn: startsOn, endsOn: endsOn)
            years = try await service.years()
        }
    }

    @discardableResult
    func createTerm(yearId: String, label: String, startsOn: String, endsOn: String) async -> Bool {
        await change(.termAdded) {
            try await service.createTerm(yearId: yearId, label: label, startsOn: startsOn, endsOn: endsOn)
            years = try await service.years()
        }
    }

    @discardableResult
    func draftException(kind: String, label: String, startsOn: String, endsOn: String) async -> Bool {
        await change(.exceptionDrafted) {
            try await service.draftException(kind: kind, label: label, startsOn: startsOn, endsOn: endsOn)
            exceptions = try await service.exceptions()
        }
    }

    @discardableResult
    func createProgramme(name: String, teachingDays: [Int]?) async -> Bool {
        await change(.programmeAdded) {
            try await service.createProgramme(name: name, teachingDays: teachingDays)
            programmes = try await service.programmes()
        }
    }

    @discardableResult
    func createRoom(name: String, campusId: String? = nil) async -> Bool {
        await change(.roomAdded) {
            try await service.createRoom(name: name, campusId: campusId)
            rooms = try await service.rooms()
        }
    }

    @discardableResult
    func archiveRoom(id: String) async -> Bool {
        await change(.roomArchived) {
            try await service.archiveRoom(id: id)
            rooms = try await service.rooms()
        }
    }

    private func change(_ done: Notice, _ work: () async throws -> Void) async -> Bool {
        notice = nil
        let ok = await attempt(work)
        if ok { notice = done }
        return ok
    }
}
