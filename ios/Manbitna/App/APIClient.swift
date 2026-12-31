import Foundation
import HTTPTypes
import OpenAPIRuntime
import OpenAPIURLSession
import Attendance004
import Demo010
import Inbox005
import Scheduling003
import Students002
import Tuition006
import Home012
import Inventory021
import Activities047
import Suggestions030
import Conversations031
import Progress029
import ExtraSessions039
import Presence038
import Changes066
import Directories018
import Workspace001
import Behaviour040 // 040 behaviour notes
import PupilAbsences059
import Notifications037
import NotificationCenter041
import Spotlight044

/// A request that got no usable answer from the school (015 FR-030, FR-039), as on Android
/// (`api/Transport.kt`): offline, timed out, or not the API's JSON (a Wi-Fi sign-in page, a cut body).
enum TransportFailure: String, Error, Sendable {
    case offline = "network_unavailable"
    case timeout = "network_timeout"
    case unrecognized = "unrecognized_response"
}

/// An answer from the school that refused the request: RFC 9457 problem details (001 `Problem`).
/// `title` is already localised by the server from `Accept-Language`.
struct APIProblem: Error, Sendable, Equatable, Decodable {
    var status: Int
    var code: String
    var title: String
    var errors: [String: String]?
    /// 032 FR-014: the server's `X-Request-ID` of the failed call and the app's own `X-Client-Request-ID`.
    var requestId: String?
    var clientRequestId: String?
    // 004 `Problem` extras, present only with their code.
    /// `roster_incomplete`: pupils without a mark.
    var missing: [String]?
    /// `roster_incomplete`: the current roster.
    var roster: [RosterPupil]?
    /// `register_submitted`: the register as submitted.
    var register: RegisterSummary?
    /// `no_register_for_session`: the day register's anchor session.
    var anchorSessionId: String?
    /// `absence_overlaps`: the existing absence.
    var existingAbsenceId: String?
    /// The `rate_limited` of a second reminder: when the first one of the hour was sent.
    var firstRemindedAt: String?
    /// A wrong sign-in code (`code_invalid`): how many tries are left.
    var attemptsLeft: Int?
    /// `cover_conflict`: the decision now in force, so the second person sees what the first one decided.
    var currentDecision: CurrentCoverDecision?
    // 002 `ConfirmationRequired` extras (a 409 with advisory findings).
    /// Which `confirmations` field the same request must carry to go through.
    var needs: [String]?
    /// The records the server found.
    var matches: [Students002.Components.Schemas.ConflictMatch]?
    // 003 `Problem` extras.
    /// `slot_clash` and `publication_blocked`: what is already booked, one item each.
    var clashes: [ProblemClash]?
    /// `capacity_exceeded`: the same call may be repeated with a reason.
    var canOverride: Bool?
    /// 039 `CheckProblem`: the availability check a refused add or edit carries.
    var check: Extra.Check?
    /// 059: the report a 409 names, to change instead or as it is now.
    var absence: AbsenceNotice?

    /// Worth sending again unchanged (004 R3).
    var isRetryable: Bool { status == 408 || status == 429 || status >= 500 }
}

extension APIProblem {
    private enum CodingKeys: String, CodingKey {
        case status, code, title, errors, missing, roster, register
        case anchorSessionId = "anchor_session_id", existingAbsenceId = "existing_absence_id"
        case firstRemindedAt = "first_reminded_at"
        case attemptsLeft = "attempts_left"
        case currentDecision = "current_decision"
        case needs, matches, clashes
        case canOverride = "can_override"
        case check
        case absence = "notice"
    }

    /// The RFC 9457 fields are required as before; an extra that does not decode is left out
    /// rather than losing the problem's code.
    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        status = try c.decode(Int.self, forKey: .status)
        code = try c.decode(String.self, forKey: .code)
        title = try c.decode(String.self, forKey: .title)
        errors = try c.decodeIfPresent([String: String].self, forKey: .errors)
        missing = try? c.decodeIfPresent([String].self, forKey: .missing)
        roster = try? c.decodeIfPresent([RosterPupil].self, forKey: .roster)
        register = try? c.decodeIfPresent(RegisterSummary.self, forKey: .register)
        anchorSessionId = try? c.decodeIfPresent(String.self, forKey: .anchorSessionId)
        existingAbsenceId = try? c.decodeIfPresent(String.self, forKey: .existingAbsenceId)
        firstRemindedAt = try? c.decodeIfPresent(String.self, forKey: .firstRemindedAt)
        attemptsLeft = try? c.decodeIfPresent(Int.self, forKey: .attemptsLeft)
        currentDecision = try? c.decodeIfPresent(CurrentCoverDecision.self, forKey: .currentDecision)
        needs = try? c.decodeIfPresent([String].self, forKey: .needs)
        matches = try? c.decodeIfPresent([Students002.Components.Schemas.ConflictMatch].self, forKey: .matches)
        clashes = try? c.decodeIfPresent([ProblemClash].self, forKey: .clashes)
        canOverride = try? c.decodeIfPresent(Bool.self, forKey: .canOverride)
        check = try? c.decodeIfPresent(Extra.Check.self, forKey: .check)
        absence = try? c.decodeIfPresent(AbsenceNotice.self, forKey: .absence)
    }
}

/// One item of a 003 `Clash`: what a refused slot meets. Times stay text (`HH:MM`, school-local).
struct ProblemClash: Decodable, Sendable, Equatable {
    var resource: String
    var resourceName: String?
    var groupLabel: String?
    var startTime: String
    var endTime: String
    /// Set on the blocking items of a publication check.
    var code: String?

    private enum CodingKeys: String, CodingKey {
        case resource, code
        case resourceName = "resource_name", groupLabel = "group_label"
        case startTime = "start_time", endTime = "end_time"
    }
}

/// The part of a 004 `CoverDecision` a `cover_conflict` shows. The timestamp stays text: a problem body is
/// read with a plain `JSONDecoder`, which has no ISO 8601 strategy.
struct CurrentCoverDecision: Decodable, Sendable, Equatable {
    var id: String
    var kind: String
    var note: String?
    var changeReason: String?
    var decidedBy: String?
    var decidedAt: String?
    var substituteName: String?

    private enum CodingKeys: String, CodingKey {
        case id, kind, note, substitute
        case changeReason = "change_reason", decidedBy = "decided_by", decidedAt = "decided_at"
    }

    private struct Substitute: Decodable { var name: String }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        kind = try c.decode(String.self, forKey: .kind)
        note = try? c.decodeIfPresent(String.self, forKey: .note)
        changeReason = try? c.decodeIfPresent(String.self, forKey: .changeReason)
        decidedBy = try? c.decodeIfPresent(String.self, forKey: .decidedBy)
        decidedAt = try? c.decodeIfPresent(String.self, forKey: .decidedAt)
        substituteName = (try? c.decodeIfPresent(Substitute.self, forKey: .substitute))?.name
    }
}

/// What every screen needs to tell apart (015 FR-030).
enum APIError: Error, Sendable, Equatable {
    case transport(TransportFailure)
    /// The session is no longer valid (`401`): sign in again; offline work waits (research R4).
    case unauthenticated
    case problem(APIProblem)

    var isRetryable: Bool {
        switch self {
        case .transport: true
        case .unauthenticated: false
        case .problem(let p): p.isRetryable
        }
    }

    static func from(_ error: any Error) -> APIError {
        if let e = error as? APIError { return e }
        if let e = error as? ClientError { return from(e.underlyingError) }
        if let p = error as? APIProblem { return p.status == 401 ? .unauthenticated : .problem(p) }
        if let u = error as? URLError {
            switch u.code {
            case .timedOut: return .transport(.timeout)
            case .cancelled: return .transport(.offline)
            default: return .transport(.offline)
            }
        }
        if error is DecodingError { return .transport(.unrecognized) }
        return .transport(.unrecognized)
    }
}

/// Supplies the bearer token and the person's effective language to every request.
protocol APICredentials: Sendable {
    func bearerToken() async -> String?
    func language() async -> String?
    /// Called once per `401` so the session can be marked invalid without dropping offline work.
    func sessionRejected() async
}

/// Bearer and `Accept-Language` headers; non-2xx problem responses become thrown `APIProblem`s, so
/// generated `Output` enums only ever carry the success cases a screen asked for.
struct ManbitnaMiddleware: ClientMiddleware {
    let credentials: any APICredentials

    func intercept(
        _ request: HTTPRequest, body: HTTPBody?, baseURL: URL, operationID: String,
        next: @Sendable (HTTPRequest, HTTPBody?, URL) async throws -> (HTTPResponse, HTTPBody?)
    ) async throws -> (HTTPResponse, HTTPBody?) {
        var request = request
        if let token = await credentials.bearerToken() { request.headerFields[.authorization] = "Bearer \(token)" }
        if let language = await credentials.language() { request.headerFields[.acceptLanguage] = language }
        request.headerFields[.accept] = request.headerFields[.accept] ?? "application/json"
        // 032 FR-014: one id per call, kept until the call ends.
        let clientRequestId = UUID().uuidString.lowercased()
        request.headerFields[.clientRequestID] = clientRequestId
        let (response, responseBody) = try await next(request, body, baseURL)
        let requestId = response.headerFields[.requestID]
        TelemetryHub.current.api(operation: operationID, status: Int(response.status.code))
        guard response.status.code >= 400 else {
            // 028 FR-036: a write the school accepted makes every kept screen load again when it reappears.
            if Self.isWrite(request.method) { DataRevision.bump() }
            return (response, responseBody)
        }
        if response.status.code == 401 { await credentials.sessionRejected() }
        var data = Data()
        if let responseBody { data = try await Data(collecting: responseBody, upTo: 64 * 1024) }
        if var problem = try? JSONDecoder().decode(APIProblem.self, from: data) {
            problem.status = Int(response.status.code)
            throw Self.reported(problem, requestId: requestId, clientRequestId: clientRequestId)
        }
        // A proxy page or an empty error: keep the status so retry rules still apply.
        let empty = APIProblem(status: Int(response.status.code), code: "http_\(response.status.code)", title: "", errors: nil)
        throw Self.reported(empty, requestId: requestId, clientRequestId: clientRequestId)
    }

    static func isWrite(_ method: HTTPRequest.Method) -> Bool { method != .get && method != .head }

    /// Carries both ids on the problem and reports server faults (5xx) as handled errors; a 4xx is the
    /// person's own refusal, not a defect.
    private static func reported(_ problem: APIProblem, requestId: String?, clientRequestId: String) -> APIProblem {
        var problem = problem
        problem.requestId = requestId
        problem.clientRequestId = clientRequestId
        if problem.status >= 500 {
            TelemetryHub.current.capture(problem, requestId: requestId, clientRequestId: clientRequestId)
        }
        return problem
    }
}

extension HTTPField.Name {
    static let requestID = HTTPField.Name("X-Request-ID")!
    static let clientRequestID = HTTPField.Name("X-Client-Request-ID")!
}

/// The server writes timestamps both as `2026-12-05T08:00:00.123+00:00` and `2026-12-05T08:00:00Z`
/// (contract audit); the runtime's default transcoder accepts only one of them.
struct LenientISO8601: DateTranscoder {
    private static let fractional = Date.ISO8601FormatStyle(includingFractionalSeconds: true)
    private static let whole = Date.ISO8601FormatStyle()

    func encode(_ date: Date) throws -> String { Self.whole.format(date) }

    func decode(_ string: String) throws -> Date {
        if let d = try? Self.fractional.parse(string) { return d }
        if let d = try? Self.whole.parse(string) { return d }
        throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "Not an ISO 8601 date: \(string)"))
    }
}

/// One client per feature contract, sharing transport and middleware (research R3).
struct API: Sendable {
    let workspace: Workspace001.Client
    let students: Students002.Client
    let scheduling: Scheduling003.Client
    let attendance: Attendance004.Client
    let inbox: Inbox005.Client
    let notifications: Notifications037.Client
    let notificationCenter: NotificationCenter041.Client
    let spotlight: Spotlight044.Client
    let demo: Demo010.Client
    let tuition: Tuition006.Client
    let home: Home012.Client
    let inventory: Inventory021.Client
    let activities: Activities047.Client
    let directories: Directories018.Client
    let suggestions: Suggestions030.Client
    let conversations: Conversations031.Client
    let progress: Progress029.Client
    let extraSessions: ExtraSessions039.Client
    let presence: Presence038.Client
    let behaviour: Behaviour040.Client // 040 behaviour notes
    let absences: PupilAbsences059.Client
    let lessonChanges: Changes066.Client
    private let baseURL: URL
    private let transport: URLSessionTransport
    private let middleware: ManbitnaMiddleware

    /// 10 s to connect and 20 s per request, as Android (`CONNECT_TIMEOUT_MS`, `READ_TIMEOUT_MS`).
    init(baseURL: URL = API.configuredBaseURL, credentials: any APICredentials, session: URLSession? = nil) {
        let session = session ?? {
            let c = URLSessionConfiguration.ephemeral
            c.timeoutIntervalForRequest = 20
            c.timeoutIntervalForResource = 60
            c.waitsForConnectivity = false
            c.httpCookieStorage = nil
            c.urlCache = nil
            return URLSession(configuration: c)
        }()
        let transport = URLSessionTransport(configuration: .init(session: session))
        let middleware = ManbitnaMiddleware(credentials: credentials)
        self.baseURL = baseURL
        self.transport = transport
        self.middleware = middleware
        let middlewares: [any ClientMiddleware] = [middleware]
        let configuration = Configuration(dateTranscoder: LenientISO8601())
        workspace = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        students = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        scheduling = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        attendance = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        inbox = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        notificationCenter = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        spotlight = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        notifications = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        demo = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        tuition = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        home = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        inventory = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        activities = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        directories = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        suggestions = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        conversations = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        progress = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        extraSessions = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        presence = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        behaviour = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares) // 040 behaviour notes
        absences = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
        lessonChanges = .init(serverURL: baseURL, configuration: configuration, transport: transport, middlewares: middlewares)
    }

    enum PortraitSubject: String, Sendable {
        case student, staff
    }

    /// A JSON request the generated client cannot express: a patch whose `null` clears a field (the generator omits
    /// nil). Same middleware (bearer, language, problems) and transport as every other call; returns the body.
    func sendJSON(_ method: HTTPRequest.Method, path: String, json: Data, operation: String) async throws(APIError) -> Data {
        try await Self.run {
            var request = HTTPRequest(method: method, scheme: nil, authority: nil, path: path)
            request.headerFields[.contentType] = "application/json"
            request.headerFields[.accept] = "application/json"
            let (response, body) = try await middleware.intercept(request, body: HTTPBody(json), baseURL: baseURL, operationID: operation) {
                request, body, url in
                try await transport.send(request, body: body, baseURL: url, operationID: operation)
            }
            guard (200..<300).contains(response.status.code) else { throw APIError.transport(.unrecognized) }
            guard let body else { return Data() }
            return try await Data(collecting: body, upTo: 1 << 20)
        }
    }

    func notificationCategories(membershipId: String, change: (String, NotificationChannel, Bool, String)? = nil) async throws(APIError) -> NotificationCategories {
        try await Self.run {
            let result: Notifications037.Components.Schemas.Preferences
            if let (category, channel, enabled, key) = change {
                result = try await notifications.setNotificationCategory(
                    path: .init(membershipId: membershipId), headers: .init(idempotencyKey: key),
                    body: .json(.init(category: category, enabled: enabled, channel: channel == .email ? .email : .push))
                ).ok.body.json
            } else {
                result = try await notifications.listNotificationCategories(path: .init(membershipId: membershipId)).ok.body.json
            }
            return NotificationCategories(
                categories: result.categories.map {
                    NotificationCategory(id: $0.category, mandatory: $0.mandatory, enabled: $0.enabled, emailEnabled: $0.emailEnabled)
                },
                emailAvailable: result.emailAvailable
            )
        }
    }

    func updateProfilePhoto(membershipId: String, subject: PortraitSubject, id: String, jpeg: String?) async throws(APIError) {
        try await Self.run {
            guard let membershipId = UUID(uuidString: membershipId), let id = UUID(uuidString: id) else {
                throw APIError.transport(.unrecognized)
            }
            let path = "/m/\(membershipId.uuidString.lowercased())/profile-photos/\(subject.rawValue)/\(id.uuidString.lowercased())"
            var request = HTTPRequest(method: jpeg == nil ? .delete : .put, scheme: nil, authority: nil, path: path)
            var body: HTTPBody? = nil
            if let jpeg {
                guard let data = Data(base64Encoded: jpeg) else { throw APIError.transport(.unrecognized) }
                request.headerFields[.contentType] = "image/jpeg"
                body = HTTPBody(data)
            }
            let operation = "updateProfilePhoto"
            let (response, _) = try await middleware.intercept(request, body: body, baseURL: baseURL, operationID: operation) {
                request, body, url in
                try await transport.send(request, body: body, baseURL: url, operationID: operation)
            }
            guard response.status.code == 204 else { throw APIError.transport(.unrecognized) }
        }
    }

    /// 038: a JSON call whose body carries a member another feature added to an older contract (the 004 cancel
    /// body's `presence`, the 004 contact attempt's `presence_request` purpose). Returns the 2xx body.
    // shortcut: hand-written body; drop it once specs/004's openapi.yaml carries the 038 members.
    func sendJSON(_ method: HTTPRequest.Method, path: String, json: [String: Any], operationID: String) async throws(APIError) -> Data {
        try await Self.run {
            let data = try JSONSerialization.data(withJSONObject: json)
            var request = HTTPRequest(method: method, scheme: nil, authority: nil, path: path)
            request.headerFields[.contentType] = "application/json"
            let (response, body) = try await middleware.intercept(request, body: HTTPBody(data), baseURL: baseURL, operationID: operationID) {
                request, body, url in
                try await transport.send(request, body: body, baseURL: url, operationID: operationID)
            }
            guard (200..<300).contains(response.status.code) else { throw APIError.transport(.unrecognized) }
            guard let body else { return Data() }
            return try await Data(collecting: body, upTo: 1 << 20)
        }
    }

    /// 046: a queue list's page, print and bulk action: one path and body for every list, so no generated
    /// operation per list. Same middleware and transport as every other call.
    func queueData(_ method: HTTPRequest.Method, path: String, json: Data?) async throws(APIError) -> Data {
        try await Self.run {
            var request = HTTPRequest(method: method, scheme: nil, authority: nil, path: path)
            if json != nil { request.headerFields[.contentType] = "application/json" }
            let (response, body) = try await middleware.intercept(
                request, body: json.map { HTTPBody($0) }, baseURL: baseURL, operationID: "queueList"
            ) { request, body, url in
                try await transport.send(request, body: body, baseURL: url, operationID: "queueList")
            }
            guard (200..<300).contains(response.status.code) else { throw APIError.transport(.unrecognized) }
            guard let body else { return Data() }
            return try await Data(collecting: body, upTo: 16 << 20)
        }
    }

    /// Authenticated WebSocket request for 031 school conversations live refresh signals (`manbitna.live.v1`).
    func conversationsLiveRequest(membershipId: String) async -> URLRequest? {
        guard let token = await middleware.credentials.bearerToken(),
              var parts = URLComponents(url: baseURL, resolvingAgainstBaseURL: false)
        else { return nil }
        parts.scheme = parts.scheme == "https" ? "wss" : "ws"
        let basePath = parts.path.hasSuffix("/") ? String(parts.path.dropLast()) : parts.path
        parts.path = "\(basePath)/m/\(membershipId)/conversations/live"
        guard let url = parts.url else { return nil }
        var req = URLRequest(url: url)
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        req.setValue("manbitna.live.v1", forHTTPHeaderField: "Sec-WebSocket-Protocol")
        return req
    }

    /// `ManbitnaAPIURL` from Info.plist, set per configuration in `ios/Config/*.xcconfig`. A UI test
    /// may override it with the `MANBITNA_API_URL` launch environment (devserver on another port).
    static var configuredBaseURL: URL {
        let raw = ProcessInfo.processInfo.environment["MANBITNA_API_URL"]
            ?? Bundle.main.object(forInfoDictionaryKey: "ManbitnaAPIURL") as? String
            ?? "https://manbitna.com/api/v1"
        return URL(string: raw)!
    }

    /// A page of the school's web host (the API host without `/api/v1`), for a screen only the web has.
    static func webURL(path: String) -> URL? {
        var parts = URLComponents(url: configuredBaseURL, resolvingAgainstBaseURL: false)
        parts?.path = path
        return parts?.url
    }

    /// Runs one call and maps every failure to `APIError`, so screens handle one error type.
    static func run<T: Sendable>(_ call: () async throws -> T) async throws(APIError) -> T {
        do { return try await call() } catch { throw APIError.from(error) }
    }
}
