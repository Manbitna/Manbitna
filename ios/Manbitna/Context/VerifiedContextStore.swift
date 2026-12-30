import Foundation

/// How long a verified context stays usable without the school (004 R4, 015 FR-030). Same value as
/// Android `OFFLINE_RETENTION_MS`.
let offlineRetention: TimeInterval = 72 * 3600

/// Owner key of offline work for an account. Older servers send no account id; then the key falls
/// back to the sign-in's fingerprint, never to an email address (Android `Me.offlineAccountKey`).
func offlineAccountKey(accountId: String?, sessionFingerprint: String) -> String {
    if let accountId, !accountId.isEmpty { return "account:\(accountId)" }
    return "session:\(sessionFingerprint)"
}

/// What the app needs to draw the school without the network (data-model.md `VerifiedContext.school`),
/// from the 001 `SchoolIdentity` and `DisplaySettings`. Holds the school's own office number, never a
/// person's contact details, and no person data.
struct VerifiedSchool: Codable, Equatable, Sendable {
    var name: String
    var nameLatin: String?
    /// `SchoolIdentity.logo_url`; the image itself is cached by the image cache, not here.
    var logoReference: String?
    /// `SchoolIdentity.palette.id`.
    var paletteId: String
    /// School style key (`waha`, `daftar`); nil until the contract carries it, then the default style.
    var styleId: String?
    /// `SchoolIdentity.typeface`.
    var typeface: String
    /// `DisplaySettings.digit_system`: `arab` or `latn`.
    var digitSystem: String
    /// `DisplaySettings.month_names`: `maghreb`, `mashreq` or `egyptian`.
    var monthNames: String
    /// `DisplaySettings.calendar_display`: `gregorian`, `hijri` or `both`.
    var calendarDisplay: String
    var timezone: String
    /// `DisplaySettings.language`: the school's default language.
    var language: String
    /// `SchoolIdentity.contact_phone`: the school's own office number. Nil when the school set none, and
    /// in snapshots saved by an app version that did not keep it.
    var contactPhone: String?
    /// `DisplaySettings.weekend_days`: ISO weekdays (1 Monday to 7 Sunday) the school rests on. Nil in
    /// snapshots saved by an app version that did not keep it; never guessed then.
    var weekendDays: [Int]?
    /// `DisplaySettings.currency`: the ISO 4217 code. Nil in snapshots saved before 006 was built.
    var currency: String?
    /// `DisplaySettings.currency_minor_units` (0 to 3) when the school sends it; nil falls back to the
    /// code's usual decimals (`SchoolMoney`).
    var currencyMinorUnits: Int?
}

/// The school's last answer about one membership on this phone (data-model.md `VerifiedContext`).
/// Read offline only through `VerifiedContextStore`, which enforces the 72 hours and the session.
struct VerifiedContext: Codable, Equatable, Sendable {
    /// Owner key (`offlineAccountKey`): the account, never an email address.
    var accountId: String
    var schoolId: String
    var membershipId: String
    var role: String
    /// 001 `Permission` values as last confirmed; never widened locally.
    var permissions: [String]
    var school: VerifiedSchool
    /// When the school last confirmed this context.
    var verifiedAt: Date
    /// Raw JSON of the 001 `GET /m/{membershipId}/home` response as last loaded; decode with the
    /// generated type. Replaced by `VerifiedContextStore.updateHomeSnapshot`.
    var homeSnapshot: Data?
    /// `tokenFingerprint` of the session that fetched it; another sign-in never reads it.
    var sessionFingerprint: String
    /// The name the school holds for this membership, so headers and greetings still name the person
    /// offline (`Context.person_name`). Nil in snapshots saved by an older app version.
    var personName: String?
    /// `Context.person.form_of_address` (`f` or `m`); nil until the school sets it.
    var formOfAddress: String?
    /// `Context.office_web_url`: the role's home on the web, for what the app has no screen for.
    var officeWebUrl: String?

    var owner: ContextOwner {
        ContextOwner(accountId: accountId, schoolId: schoolId, membershipId: membershipId)
    }

    var scope: OfflineScope {
        OfflineScope(accountKey: accountId, schoolId: schoolId, membershipId: membershipId, role: role)
    }

    /// Fetched with this session and recent enough. A clock set back before `verifiedAt` is not usable.
    func isUsable(sessionFingerprint fingerprint: String, at now: Date) -> Bool {
        let age = now.timeIntervalSince(verifiedAt)
        return sessionFingerprint == fingerprint && age >= 0 && age <= offlineRetention
    }
}

/// One account, in one school, through one membership: where a verified context lives.
struct ContextOwner: Hashable, Sendable {
    let accountId: String
    let schoolId: String
    let membershipId: String
}

/// The owner of offline work (015 FR-031), as Android `OfflineScope`: one account, one school, one
/// membership and its role. `key` holds no token and no personal data.
struct OfflineScope: Hashable, Sendable {
    let accountKey: String
    let schoolId: String
    let membershipId: String
    let role: String

    var key: String { "\(accountKey)/\(schoolId)/\(membershipId)/\(role)" }
}

/// The last chosen school and membership (data-model.md `Preferences.lastContext`).
struct LastContext: Codable, Equatable, Sendable {
    let schoolId: String
    let membershipId: String
}

/// `Preferences.lastContext` in `UserDefaults` (safe to share across threads). No personal data.
struct LastContextPreference: @unchecked Sendable {
    static let key = "lastContext"

    private let defaults: UserDefaults

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    var value: LastContext? {
        get { defaults.data(forKey: Self.key).flatMap { try? JSONDecoder().decode(LastContext.self, from: $0) } }
        nonmutating set {
            if let newValue, let data = try? JSONEncoder().encode(newValue) {
                defaults.set(data, forKey: Self.key)
            } else {
                defaults.removeObject(forKey: Self.key)
            }
        }
    }
}

/// One JSON file per owner under `<root>/<account>/<school>/<membership>.json` (research R5).
/// Written atomically, protected until first unlock, excluded from backup. A context is handed out
/// only for the session that fetched it and for 72 hours after the school confirmed it, so it never
/// grants anything the school has since refused; the caller deletes it when the school says the
/// membership ended or at explicit sign-out. Files are small, so every call is one read or write.
actor VerifiedContextStore {
    private static let fileVersion = 1

    private struct File: Codable {
        let version: Int
        let context: VerifiedContext
    }

    private let root: URL
    private let now: @Sendable () -> Date
    private let fileManager = FileManager.default

    /// `Application Support/context`.
    static var defaultRoot: URL {
        let support = (try? FileManager.default.url(
            for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true
        )) ?? FileManager.default.temporaryDirectory
        return support.appendingPathComponent("context", isDirectory: true)
    }

    init(root: URL = VerifiedContextStore.defaultRoot, now: @escaping @Sendable () -> Date = { Date() }) {
        self.root = root
        self.now = now
    }

    /// Stores the context the school just confirmed, replacing the previous one of the same owner.
    /// Without a `homeSnapshot` the previous snapshot is kept when the role is unchanged.
    func save(_ context: VerifiedContext) throws {
        var context = context
        if context.homeSnapshot == nil, let previous = readFile(at: url(for: context.owner)), previous.role == context.role {
            context.homeSnapshot = previous.homeSnapshot
        }
        try write(context)
    }

    /// Stores the role home as last loaded for a context that is still usable for `sessionFingerprint`.
    /// Does not move `verifiedAt`: a home does not confirm the permissions. Returns false (and
    /// writes nothing) when there is no usable context for the owner.
    @discardableResult
    func updateHomeSnapshot(_ snapshot: Data, for owner: ContextOwner, sessionFingerprint: String) throws -> Bool {
        guard var context = readFile(at: url(for: owner)),
              context.isUsable(sessionFingerprint: sessionFingerprint, at: now())
        else { return false }
        context.homeSnapshot = snapshot
        try write(context)
        return true
    }

    /// The context while the school cannot be reached: nil when absent, unreadable, fetched with
    /// another session, or older than 72 hours.
    func usableContext(for owner: ContextOwner, sessionFingerprint: String) -> VerifiedContext? {
        readFile(at: url(for: owner)).flatMap { $0.isUsable(sessionFingerprint: sessionFingerprint, at: now()) ? $0 : nil }
    }

    /// Every usable context of one account (to choose a role offline when none was chosen before).
    func usableContexts(accountId: String, sessionFingerprint: String) -> [VerifiedContext] {
        allFiles(accountId: accountId)
            .filter { $0.isUsable(sessionFingerprint: sessionFingerprint, at: now()) }
            .sorted { ($0.schoolId, $0.membershipId) < ($1.schoolId, $1.membershipId) }
    }

    /// Deletes one owner's context (the membership ended, or the school refused it).
    func remove(_ owner: ContextOwner) throws {
        try removeItem(at: url(for: owner))
    }

    /// Deletes every context of an account (explicit sign-out of that account).
    func removeAll(accountId: String) throws {
        try removeItem(at: root.appendingPathComponent(Self.component(accountId), isDirectory: true))
    }

    /// Deletes every context on the phone (demo reset, first launch after a reinstall).
    func removeAll() throws {
        try removeItem(at: root)
    }

    /// The school reported which memberships the account still holds: deletes the others' contexts
    /// and returns them (Android `OfflineWork.onVerified`).
    @discardableResult
    func removeEnded(accountId: String, held: Set<String>) throws -> [ContextOwner] {
        let ended = allFiles(accountId: accountId).filter { !held.contains($0.membershipId) }.map(\.owner)
        for owner in ended { try remove(owner) }
        return ended
    }

    private func write(_ context: VerifiedContext) throws {
        let file = url(for: context.owner)
        try prepareDirectory(file.deletingLastPathComponent())
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .millisecondsSince1970
        let data = try encoder.encode(File(version: Self.fileVersion, context: context))
        try data.write(to: file, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
    }

    /// Creates the directory chain below `root`, excluded from backup, protected until first unlock.
    private func prepareDirectory(_ directory: URL) throws {
        let attributes: [FileAttributeKey: Any] = [.protectionKey: FileProtectionType.completeUntilFirstUserAuthentication]
        try fileManager.createDirectory(at: directory, withIntermediateDirectories: true, attributes: attributes)
        var excluded = URLResourceValues()
        excluded.isExcludedFromBackup = true
        var folder = root
        try folder.setResourceValues(excluded)
    }

    /// A file that is missing, unreadable, from another version, or does not belong to the path it
    /// sits at is treated as absent (and removed): never guessed at, never shown.
    private func readFile(at file: URL) -> VerifiedContext? {
        guard let data = try? Data(contentsOf: file) else { return nil }
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .millisecondsSince1970
        guard let stored = try? decoder.decode(File.self, from: data), stored.version == Self.fileVersion,
              url(for: stored.context.owner) == file
        else {
            try? fileManager.removeItem(at: file)
            return nil
        }
        return stored.context
    }

    private func allFiles(accountId: String) -> [VerifiedContext] {
        let account = root.appendingPathComponent(Self.component(accountId), isDirectory: true)
        guard let schools = try? fileManager.contentsOfDirectory(at: account, includingPropertiesForKeys: nil) else { return [] }
        return schools.flatMap { school -> [VerifiedContext] in
            let files = (try? fileManager.contentsOfDirectory(at: school, includingPropertiesForKeys: nil)) ?? []
            return files.filter { $0.pathExtension == "json" }.compactMap(readFile(at:))
        }
    }

    private func removeItem(at url: URL) throws {
        guard fileManager.fileExists(atPath: url.path) else { return }
        try fileManager.removeItem(at: url)
    }

    private func url(for owner: ContextOwner) -> URL {
        root.appendingPathComponent(Self.component(owner.accountId), isDirectory: true)
            .appendingPathComponent(Self.component(owner.schoolId), isDirectory: true)
            .appendingPathComponent("\(Self.component(owner.membershipId)).json", isDirectory: false)
    }

    /// One safe path component: letters, digits, `-` and `_` stay; everything else
    /// (`:`, `/`, `.`) is percent-encoded, so no id can leave its folder or collide with
    /// another owner's.
    private static func component(_ id: String) -> String {
        let allowed = CharacterSet(charactersIn: "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_")
        let encoded = id.addingPercentEncoding(withAllowedCharacters: allowed) ?? ""
        return encoded.isEmpty ? "%00" : encoded.replacingOccurrences(of: ".", with: "%2E")
    }
}
