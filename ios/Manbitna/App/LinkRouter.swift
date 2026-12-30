import Foundation

/// Where a link or a notification leads (FR-009, FR-017). The router only decides; it never opens
/// anything, never calls the school and never consumes an invitation: the person must still choose
/// to accept it after signing in (014 US1-2).
enum LinkRoute: Equatable, Sendable {
    /// `/i/{token}`: an invitation. `host` is the address the link came from (apex, staging or a
    /// school address), lowercase.
    case invitation(token: String, host: String)
    /// `/inbox/open/{locator}`: an inbox alert. `schoolSlug` is set when the link came from a school
    /// address (014); the locator names the membership either way (`InboxLocator.membershipId`).
    case inboxOpen(locator: String, schoolSlug: String?, dispatchId: String? = nil)
    /// `/presence/{requestId}` (038): a presence request, opened in the membership open now.
    case presence(requestId: String)
    /// A lock-screen quick reply to an urgent presence request (038 FR-031): the alert's locator and the action id.
    case presenceReply(locator: String, action: String)
    /// `/p/{code}` (061): a printed sheet; `code` is the whole link, which the school reads.
    case sheet(code: String)
    /// Not for the app: hand a link to Safari, ignore a notification.
    case external
}

/// An inbox alert locator: 43 base64url characters carrying the membership id and the recipient
/// (005 `delivery::locator`). Same validation as Android (`InboxLink.kt`).
enum InboxLocator {
    static func isValid(_ value: String) -> Bool {
        guard value.utf8.count == 43, let last = value.last, "AEIMQUYcgkosw048".contains(last) else { return false }
        return value.utf8.allSatisfy { byte in
            (byte >= 0x30 && byte <= 0x39) || (byte >= 0x41 && byte <= 0x5A) || (byte >= 0x61 && byte <= 0x7A)
                || byte == 0x2D || byte == 0x5F
        }
    }

    /// The membership the alert is for (the first 16 bytes), lowercase; nil for an invalid locator.
    static func membershipId(_ locator: String) -> String? {
        guard isValid(locator) else { return nil }
        let base64 = locator.replacingOccurrences(of: "-", with: "+").replacingOccurrences(of: "_", with: "/") + "="
        guard let data = Data(base64Encoded: base64), data.count == 32 else { return nil }
        let b = [UInt8](data.prefix(16))
        let uuid = UUID(uuid: (b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]))
        return uuid.uuidString.lowercased()
    }
}

/// Port of Android's `InboxLink.kt` and `MainActivity.openLink`, with the school addresses of 014
/// added (Android lists only the apex and staging hosts: a gap recorded in 015/014, research R8).
struct LinkRouter: Sendable {
    static let apexHost = "manbitna.com"
    static let stagingHost = "staging.manbitna.com"
    static let invitationPrefix = "/i/"
    static let inboxPrefix = "/inbox/open/"

    /// Names a school address may not use, as `crates/app/src/school_host.rs`.
    private static let reservedSlugs: Set<String> = ["demo", "staging", "send", "rsend", "www"]

    /// The API origin, accepted for inbox links only so a development server's own links open the app
    /// (Android `inboxLocatorFromUri`). Nil in release.
    let apiOrigin: URL?

    init(apiOrigin: URL? = nil) {
        self.apiOrigin = apiOrigin
    }

    /// The school slug of `<slug>.manbitna.com`: 3 to 40 lowercase letters, digits or hyphens, no
    /// hyphen at either end, not `xn--…` and not a reserved name. Nil for any other host.
    static func schoolSlug(forHost host: String) -> String? {
        guard let slug = host.hasSuffix("." + apexHost) ? String(host.dropLast(apexHost.count + 1)) : nil,
              (3...40).contains(slug.utf8.count),
              !slug.hasPrefix("-"), !slug.hasSuffix("-"), !slug.hasPrefix("xn--"),
              !reservedSlugs.contains(slug),
              slug.utf8.allSatisfy({ ($0 >= 0x61 && $0 <= 0x7A) || ($0 >= 0x30 && $0 <= 0x39) || $0 == 0x2D })
        else { return nil }
        return slug
    }

    /// A universal link (or any URL the system hands over).
    func route(_ url: URL) -> LinkRoute {
        guard let parts = URLComponents(url: url, resolvingAgainstBaseURL: false),
              let host = parts.host?.lowercased(), parts.user == nil, parts.password == nil
        else { return .external }
        let path = parts.percentEncodedPath
        let plainInbox = parts.query == nil && parts.fragment == nil
        let dispatchId = parts.fragment == nil ? Self.dispatchQuery(in: parts.queryItems) : nil
        let inboxQueryAllowed = parts.query == nil || dispatchId != nil

        if isApiOrigin(parts) {
            guard inboxQueryAllowed, parts.fragment == nil, let locator = Self.locator(inPath: path) else { return .external }
            return .inboxOpen(locator: locator, schoolSlug: nil, dispatchId: dispatchId)
        }
        guard parts.scheme?.lowercased() == "https", parts.port == nil || parts.port == 443 else { return .external }
        let slug = Self.schoolSlug(forHost: host)
        guard host == Self.apexHost || host == Self.stagingHost || slug != nil else { return .external }
        if inboxQueryAllowed, parts.fragment == nil, let locator = Self.locator(inPath: path) {
            return .inboxOpen(locator: locator, schoolSlug: slug, dispatchId: dispatchId)
        }
        if plainInbox, path.hasPrefix("/p/") {
            return .sheet(code: url.absoluteString)
        }
        if let token = Self.invitationToken(inPath: path) {
            return .invitation(token: token, host: host)
        }
        if plainInbox, let id = Self.presenceRequest(inPath: path) {
            return .presence(requestId: id)
        }
        return .external
    }

    /// The `userInfo` of a notification (APNs body, 017 contract): its `path` key holds the same
    /// `/inbox/open/{locator}` path as the link. Invitations are never sent as alerts.
    func route(notification userInfo: [AnyHashable: Any]) -> LinkRoute {
        guard let path = userInfo["path"] as? String, let locator = Self.locator(inPath: path) else { return .external }
        let dispatchId = (userInfo["id"] as? String).flatMap { Self.validDispatchId($0) }
        return .inboxOpen(locator: locator, schoolSlug: nil, dispatchId: dispatchId)
    }

    private static func dispatchQuery(in items: [URLQueryItem]?) -> String? {
        guard let items, items.count == 1, items[0].name == "d", let value = items[0].value else { return nil }
        return validDispatchId(value)
    }

    private static func validDispatchId(_ value: String) -> String? {
        UUID(uuidString: value) != nil ? value : nil
    }

    private func isApiOrigin(_ parts: URLComponents) -> Bool {
        guard let api = apiOrigin.flatMap({ URLComponents(url: $0, resolvingAgainstBaseURL: false) }) else { return false }
        return parts.scheme?.lowercased() == api.scheme?.lowercased() && parts.host?.lowercased() == api.host?.lowercased()
            && parts.port == api.port
    }

    private static func locator(inPath path: String) -> String? {
        guard path.hasPrefix(inboxPrefix) else { return nil }
        let locator = String(path.dropFirst(inboxPrefix.count))
        return InboxLocator.isValid(locator) ? locator : nil
    }

    static let presencePrefix = "/presence/"

    /// 038: `/presence/{uuid}`, the request id lowercase; nil for anything else.
    static func presenceRequest(inPath path: String) -> String? {
        guard path.hasPrefix(presencePrefix), let id = UUID(uuidString: String(path.dropFirst(presencePrefix.count))) else { return nil }
        return id.uuidString.lowercased()
    }

    /// Android `extractInvitationToken`: one segment after `/i/`, a trailing slash allowed.
    private static func invitationToken(inPath path: String) -> String? {
        guard path.hasPrefix(invitationPrefix) else { return nil }
        var token = Substring(path.dropFirst(invitationPrefix.count))
        while token.hasSuffix("/") { token = token.dropLast() }
        return token.isEmpty || token.contains("/") ? nil : String(token)
    }
}
