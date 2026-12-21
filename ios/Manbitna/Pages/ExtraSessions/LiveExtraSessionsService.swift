import ExtraSessions039
import Foundation
import Scheduling003

private typealias ES = ExtraSessions039.Components.Schemas

/// The 039 API for one membership: the only place the extra-session pages meet the generated client.
struct LiveExtraSessionsService: ExtraSessionsService {
    let api: API
    let membershipId: String

    private var client: ExtraSessions039.Client { api.extraSessions }

    func check(_ input: Extra.Input) async throws(APIError) -> Extra.Check {
        let (client, id, body) = (client, membershipId, Self.body(input))
        return Self.check(try await API.run { try await client.checkExtraSession(path: .init(membershipId: id), body: .json(body)).ok.body.json })
    }

    func list(period: Extra.Period, filter: Extra.Filter?) async throws(APIError) -> Extra.Page {
        let (client, id) = (client, membershipId)
        let query = ExtraSessions039.Operations.ListExtraSessions.Input.Query(
            period: .init(rawValue: period.rawValue), filter: filter.flatMap { .init(rawValue: $0.rawValue) }
        )
        let page = try await API.run { try await client.listExtraSessions(path: .init(membershipId: id), query: query).ok.body.json }
        return Extra.Page(
            items: page.items.map(Self.session),
            summary: .init(count: page.summary.count ?? 0, byTeachers: page.summary.byTeachers ?? 0, minutes: page.summary.minutes ?? 0)
        )
    }

    func add(_ input: Extra.Input) async throws(APIError) -> Extra.Added {
        let (client, id, body) = (client, membershipId, Self.body(input))
        let output = try await API.run { try await client.addExtraSession(path: .init(membershipId: id), body: .json(body)) }
        switch output {
        case .created(let created):
            guard case .json(let session) = created.body else { throw .transport(.unrecognized) }
            return .created(Self.session(session))
        case .accepted(let accepted):
            guard case .json(let draft) = accepted.body else { throw .transport(.unrecognized) }
            return .draft(changeId: draft.changeId)
        default:
            throw .transport(.unrecognized)
        }
    }

    func detail(id: String) async throws(APIError) -> Extra.Detail {
        let (client, m) = (client, membershipId)
        let detail = try await API.run {
            try await client.getExtraSession(path: .init(membershipId: m, sessionId: id)).ok.body.json
        }
        return Extra.Detail(
            session: Self.session(detail.value1), reason: detail.value2.reason, check: detail.value2.check.map(Self.check),
            history: (detail.value2.history ?? []).map {
                Extra.Event(kind: $0.kind ?? "", actor: $0.actor, channel: $0.channel, at: $0.at, reason: $0.reason)
            }
        )
    }

    /// Through `API.sendJSON`: a cleared room, note or reason must reach the school as `null`.
    func edit(id: String, _ input: Extra.Input) async throws(APIError) -> Extra.Session {
        guard let m = UUID(uuidString: membershipId), let s = UUID(uuidString: id) else { throw .transport(.unrecognized) }
        let json = try ExtraEdit.json(input)
        let data = try await api.sendJSON(
            .patch, path: "/m/\(m.uuidString.lowercased())/extra-sessions/\(s.uuidString.lowercased())", json: json,
            operation: "editExtraSession"
        )
        guard let session = try? JSONDecoder().decode(ES.ExtraSession.self, from: data) else { throw .transport(.unrecognized) }
        return Self.session(session)
    }

    func cancel(id: String, reason: String?) async throws(APIError) -> Extra.Session {
        let (client, m) = (client, membershipId)
        return Self.session(try await API.run {
            try await client.cancelExtraSession(path: .init(membershipId: m, sessionId: id), body: .json(.init(reason: reason))).ok.body.json
        })
    }

    func markSeen(id: String) async throws(APIError) {
        let (client, m) = (client, membershipId)
        _ = try await API.run { try await client.markExtraSessionSeen(path: .init(membershipId: m, sessionId: id)).noContent }
    }

    func markAllSeen() async throws(APIError) {
        let (client, m) = (client, membershipId)
        _ = try await API.run { try await client.markAllExtraSessionsSeen(path: .init(membershipId: m)).noContent }
    }

    func types(all: Bool) async throws(APIError) -> [Extra.SessionType] {
        let (client, m) = (client, membershipId)
        return try await API.run {
            try await client.listExtraSessionTypes(path: .init(membershipId: m), query: .init(all: all ? true : nil)).ok.body.json
        }.map(Self.type)
    }

    func addType(label: String) async throws(APIError) -> Extra.SessionType {
        let (client, m) = (client, membershipId)
        return Self.type(try await API.run {
            try await client.addExtraSessionType(path: .init(membershipId: m), body: .json(.init(label: label))).created.body.json
        })
    }

    func changeType(id: String, label: String?, active: Bool?) async throws(APIError) -> Extra.SessionType {
        let (client, m) = (client, membershipId)
        return Self.type(try await API.run {
            try await client.changeExtraSessionType(
                path: .init(membershipId: m, typeId: id), body: .json(.init(label: label, active: active))
            ).ok.body.json
        })
    }

    func groups() async throws(APIError) -> [Sched.Ref] {
        let (client, m) = (api.scheduling, membershipId)
        return try await API.run { try await client.listGroups(path: .init(membershipId: m)).ok.body.json.items }
            .filter { !$0.archived }.map { Sched.Ref(id: $0.id, name: $0.label) }
    }

    func rooms() async throws(APIError) -> [Sched.Ref] {
        let (client, m) = (api.scheduling, membershipId)
        return try await API.run { try await client.listRooms(path: .init(membershipId: m)).ok.body.json }
            .map { Sched.Ref(id: $0.id, name: $0.name) }
    }

    // MARK: Mapping

    private static func body(_ input: Extra.Input) -> ES.ExtraSessionInput {
        ES.ExtraSessionInput(
            groupId: input.groupId, date: input.date, start: input.start, end: input.end, teacherId: input.teacherId,
            roomId: input.roomId, typeId: input.typeId, note: input.note, reason: input.reason, draft: input.draft ? true : nil,
            sessionId: input.sessionId
        )
    }

    private static func check(_ result: ES.CheckResult) -> Extra.Check {
        Extra.Check(
            findings: result.findings.map {
                Extra.Finding(kind: $0.kind.rawValue, severity: $0.severity.rawValue, text: $0.text, field: $0.field?.rawValue, pupils: $0.pupils)
            },
            freeRooms: result.freeRooms.compactMap { room in room.id.map { Sched.Ref(id: $0, name: room.name ?? "") } },
            freeTeachers: result.freeTeachers?.compactMap { t in
                t.id.map { Extra.TeacherChoice(id: $0, name: t.name ?? "", free: t.free ?? false, whyNot: t.whyNot) }
            }
        )
    }

    private static func type(_ type: ES.SessionType) -> Extra.SessionType {
        Extra.SessionType(id: type.id, label: type.label, defaultKey: type.defaultKey?.rawValue, active: type.active)
    }

    private static func session(_ s: ES.ExtraSession) -> Extra.Session {
        Extra.Session(
            id: s.sessionId, group: Sched.Ref(id: s.group.id ?? "", name: s.group.label ?? ""), date: s.date, start: s.start, end: s.end,
            room: s.room.flatMap { room in room.id.map { Sched.Ref(id: $0, name: room.name ?? "") } },
            teacher: Sched.Ref(id: s.teacher.id ?? "", name: s.teacher.name ?? ""), type: type(s._type), note: s.note,
            status: s.status.rawValue, addedByRole: s.addedByRole.rawValue, addedByName: s.addedByName, seen: s.seen,
            needsDecision: s.needsDecision, editable: s.editable
        )
    }
}

/// The body of an edit: every field the form holds, `null` for a room, note or reason left empty, so clearing one
/// is sent rather than read as "unchanged". The group is never sent (an edit does not move a session to another group).
enum ExtraEdit {
    static func object(_ input: Extra.Input) -> [String: Any] {
        func orNull(_ value: String?) -> Any { value.flatMap { $0.isEmpty ? nil : $0 } ?? NSNull() }
        var body: [String: Any] = [
            "date": input.date, "start": input.start, "end": input.end, "type_id": input.typeId,
            "room_id": orNull(input.roomId), "note": orNull(input.note), "reason": orNull(input.reason),
        ]
        if let teacher = input.teacherId, !teacher.isEmpty { body["teacher_id"] = teacher }
        return body
    }

    static func json(_ input: Extra.Input) throws(APIError) -> Data {
        guard let data = try? JSONSerialization.data(withJSONObject: object(input), options: [.sortedKeys]) else {
            throw .transport(.unrecognized)
        }
        return data
    }
}
