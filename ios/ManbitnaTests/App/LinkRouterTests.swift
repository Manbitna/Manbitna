import Foundation
import Testing
@testable import Manbitna

/// Universal links and notification payloads (FR-009, FR-017; contracts/push-and-links.md).
struct LinkRouterTests {
    private static let membership = "0f8fad5b-d9cb-469f-a165-70867728950e"
    /// 16 bytes of the membership id then 16 of the recipient, base64url: 43 characters ending in `A`.
    private static let locator: String = {
        let bytes = withUnsafeBytes(of: UUID(uuidString: membership)!.uuid) { Array($0) } + [UInt8](repeating: 0x2A, count: 16)
        return Data(bytes).base64EncodedString()
            .replacingOccurrences(of: "+", with: "-").replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: "=", with: "")
    }()

    private let router = LinkRouter()

    private func route(_ link: String) -> LinkRoute { router.route(URL(string: link)!) }

    @Test func locatorFixtureIsValidAndNamesItsMembership() {
        #expect(InboxLocator.isValid(Self.locator))
        #expect(InboxLocator.membershipId(Self.locator) == Self.membership)
    }

    @Test func inboxLinkOnApexAndStagingHasNoSchool() {
        let apex = route("https://manbitna.com/inbox/open/\(Self.locator)")
        #expect(apex == .inboxOpen(locator: Self.locator, schoolSlug: nil))
        #expect(route("https://staging.manbitna.com/inbox/open/\(Self.locator)") == .inboxOpen(locator: Self.locator, schoolSlug: nil))
    }

    @Test func schoolHostGivesItsSlug() {
        #expect(route("https://sidr.manbitna.com/inbox/open/\(Self.locator)") == .inboxOpen(locator: Self.locator, schoolSlug: "sidr"))
        #expect(route("https://SIDR.Manbitna.com:443/inbox/open/\(Self.locator)") == .inboxOpen(locator: Self.locator, schoolSlug: "sidr"))
        #expect(route("https://nour-2.manbitna.com/i/abc123") == .invitation(token: "abc123", host: "nour-2.manbitna.com"))
    }

    @Test func invitationOnEveryAllowedHost() {
        #expect(route("https://manbitna.com/i/tok_1-A") == .invitation(token: "tok_1-A", host: "manbitna.com"))
        #expect(route("https://staging.manbitna.com/i/tok/") == .invitation(token: "tok", host: "staging.manbitna.com"))
        #expect(route("https://manbitna.com/i/tok?utm=x#f") == .invitation(token: "tok", host: "manbitna.com"))
    }

    @Test func invitationIsOnlyParsed() {
        // Same link, same answer, no state: opening never consumes it (014 US1-2).
        let first = route("https://manbitna.com/i/once")
        let second = route("https://manbitna.com/i/once")
        #expect(first == second)
        #expect(first == .invitation(token: "once", host: "manbitna.com"))
    }

    @Test func unknownHostGoesToSafari() {
        #expect(route("https://example.com/i/tok") == .external)
        #expect(route("https://manbitna.com.evil.test/inbox/open/\(Self.locator)") == .external)
        #expect(route("https://evilmanbitna.com/i/tok") == .external)
        #expect(route("https://a.b.manbitna.com/i/tok") == .external)
        #expect(route("https://user@manbitna.com/i/tok") == .external)
        #expect(route("https://manbitna.com:8443/i/tok") == .external)
        #expect(route("http://manbitna.com/i/tok") == .external)
    }

    @Test func unknownPathGoesToSafari() {
        #expect(route("https://manbitna.com/") == .external)
        #expect(route("https://manbitna.com/s/sidr/home") == .external)
        #expect(route("https://sidr.manbitna.com/sign-in") == .external)
        #expect(route("https://manbitna.com/i/") == .external)
        #expect(route("https://manbitna.com/i/a/b") == .external)
        #expect(route("https://manbitna.com/inbox/open/") == .external)
    }

    @Test func malformedInboxLocatorGoesToSafari() {
        #expect(route("https://manbitna.com/inbox/open/short") == .external)
        #expect(route("https://manbitna.com/inbox/open/\(Self.locator)x") == .external)
        // Last character must carry zero padding bits.
        #expect(route("https://manbitna.com/inbox/open/\(Self.locator.dropLast())B") == .external)
        #expect(route("https://manbitna.com/inbox/open/\(Self.locator)?x=1") == .external)
        #expect(route("https://manbitna.com/inbox/open/\(Self.locator)#f") == .external)
    }

    @Test func malformedSchoolSlugGoesToSafari() {
        for host in [
            "ab.manbitna.com", "-sidr.manbitna.com", "sidr-.manbitna.com", "Si_dr.manbitna.com",
            "xn--abc.manbitna.com", "demo.manbitna.com", "www.manbitna.com", "send.manbitna.com",
            "rsend.manbitna.com", "\(String(repeating: "a", count: 41)).manbitna.com", ".manbitna.com",
        ] {
            #expect(route("https://\(host)/i/tok") == .external, "\(host)")
        }
        #expect(LinkRouter.schoolSlug(forHost: "abc.manbitna.com") == "abc")
        #expect(LinkRouter.schoolSlug(forHost: "\(String(repeating: "a", count: 40)).manbitna.com") != nil)
        #expect(LinkRouter.schoolSlug(forHost: "manbitna.com") == nil)
        #expect(LinkRouter.schoolSlug(forHost: "staging.manbitna.com") == nil)
    }

    @Test func developmentApiOriginOpensInboxLinksOnly() {
        let dev = LinkRouter(apiOrigin: URL(string: "http://localhost:8788/api/v1")!)
        #expect(dev.route(URL(string: "http://localhost:8788/inbox/open/\(Self.locator)")!) == .inboxOpen(locator: Self.locator, schoolSlug: nil))
        #expect(dev.route(URL(string: "http://localhost:8788/i/tok")!) == .external)
        #expect(dev.route(URL(string: "http://localhost:9999/inbox/open/\(Self.locator)")!) == .external)
        #expect(router.route(URL(string: "http://localhost:8788/inbox/open/\(Self.locator)")!) == .external)
    }

    @Test func notificationPathRoutesLikeTheLink() {
        let dispatchId = "01940000-0000-7000-8000-000000000042"
        let payload: [AnyHashable: Any] = ["aps": ["alert": ["title": "Sidr", "body": "New notice"]], "path": "/inbox/open/\(Self.locator)"]
        #expect(router.route(notification: payload) == .inboxOpen(locator: Self.locator, schoolSlug: nil))
        #expect(router.route(notification: payload) == route("https://manbitna.com/inbox/open/\(Self.locator)"))

        var withDispatch = payload
        withDispatch["id"] = dispatchId
        #expect(router.route(notification: withDispatch) == .inboxOpen(locator: Self.locator, schoolSlug: nil, dispatchId: dispatchId))
        #expect(route("https://sidr.manbitna.com/inbox/open/\(Self.locator)?d=\(dispatchId)") == .inboxOpen(locator: Self.locator, schoolSlug: "sidr", dispatchId: dispatchId))
        #expect(route("https://sidr.manbitna.com/inbox/open/\(Self.locator)?d=not-a-uuid") == .external)
    }

    @Test func notificationWithAnythingElseIsIgnored() {
        #expect(router.route(notification: [:]) == .external)
        #expect(router.route(notification: ["path": 7]) == .external)
        #expect(router.route(notification: ["path": "/inbox/open/short"]) == .external)
        #expect(router.route(notification: ["path": "/s/sidr/home"]) == .external)
        #expect(router.route(notification: ["path": "/i/tok"]) == .external)
        #expect(router.route(notification: ["path": "https://evil.test/inbox/open/\(Self.locator)"]) == .external)
    }
}
