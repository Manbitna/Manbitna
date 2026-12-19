import SwiftUI
import WebKit

/// The colours of the web's map artwork (`static/css/progress-art.css`) that the native parts around it repeat:
/// the hizb tabs, the pale footer and the folio badges. The artwork itself is the web's own (`ProgressArtView`).
enum ProgressArt {
    static func accent(repetition: Bool) -> Color { Color(artHex: repetition ? 0x163F61 : 0x0E584E) }
    static func pale(repetition: Bool) -> Color { Color(artHex: repetition ? 0xEAF1F6 : 0xEBF4EC) }
    static let folio = Color(artHex: 0xC7A969)
    static let folioFill = Color(artHex: 0xFCF5E4)
    static func deep(repetition: Bool) -> Color { Color(artHex: repetition ? 0x081D34 : 0x052F2F) }

    static func color(forState state: String) -> Color {
        switch state {
        case "learning": Color(artHex: 0x91C7FA)
        case "revision": Color(artHex: 0xFFB365)
        case "memorized": Color(artHex: 0x5CDBC0)
        case "mastered": Color(artHex: 0xFFE395)
        case "unassigned": Color(artHex: 0x526C7C)
        case "pending": Color(artHex: 0xFFA58A)
        case "partial": Color(artHex: 0xF7BD63)
        case "complete": Color(artHex: 0x65E8C1)
        default: Color(artHex: 0x50726C)
        }
    }

    // The report's hero (`.progress-hero`, `.progress-tip`, `.progress-medal`).
    static let hero = Color(artHex: 0x0D534A)
    static let heroText = Color(artHex: 0xFFFEFA)
    static let heroSoft = Color(artHex: 0xD2E7DB)
    static let heroAccent = Color(artHex: 0xFFDC95)
    static let heroRule = Color.white.opacity(0x36 / 255)
    static let avatar = Color(artHex: 0xFFEDC5)
    static let avatarText = Color(artHex: 0x795622)
    static let tip = Color(artHex: 0xF9F2DE)
    static let tipText = Color(artHex: 0x684918)
    static let medal = Color(artHex: 0xFBEEC4)
    static let medalText = Color(artHex: 0x9A6B17)
}

extension Color {
    init(artHex hex: UInt32) {
        self.init(
            .sRGB, red: Double((hex >> 16) & 0xFF) / 255, green: Double((hex >> 8) & 0xFF) / 255,
            blue: Double(hex & 0xFF) / 255, opacity: 1
        )
    }
}

/// The night-sky medallions of one pupil's page (029 FR-014, FR-031), drawn by the web itself: each map's `artHtml`
/// loaded with the school's address as base URL. One web view per map lives as long as the page, so moving to
/// another juz or period redraws the tiles in place (`mbArtUpdate`) instead of loading the page again, and the
/// last artwork of each pupil and map is kept in memory so the page opens with it.
@MainActor
final class ProgressArtStore {
    /// The last artwork of each pupil and map, for the next opening.
    private static var lastHtml: [String: String] = [:]

    let studentId: String
    private var webs: [Bool: ProgressArtWeb] = [:]

    init(studentId: String) { self.studentId = studentId }

    private func key(_ repetition: Bool) -> String { "\(studentId)|\(repetition ? "repetition" : "memorization")" }

    func web(repetition: Bool) -> ProgressArtWeb {
        if let web = webs[repetition] { return web }
        let web = ProgressArtWeb()
        webs[repetition] = web
        if let html = Self.lastHtml[key(repetition)] { web.load(html) }
        return web
    }

    /// Starts both artworks from memory, before the school answers.
    func prewarm() {
        _ = web(repetition: false)
        _ = web(repetition: true)
    }

    /// Shows a map's answer: the tiles redrawn in place when the page allows it, else its page loaded.
    func show(_ map: ProgressWire.Map) {
        let repetition = map.map == .repetition
        Self.lastHtml[key(repetition)] = map.artHtml
        web(repetition: repetition).show(map)
    }
}

/// One map's web view, with its state for the screen (drawn once, height).
@MainActor @Observable
final class ProgressArtWeb: NSObject, WKNavigationDelegate {
    /// The page has drawn at least once: the skeleton gives way.
    private(set) var drawn = false
    private(set) var height: CGFloat?
    @ObservationIgnored var onHizb: ((Int) -> Void)?
    @ObservationIgnored let view: WKWebView
    @ObservationIgnored private var html: String?
    @ObservationIgnored private var loading = false

    private struct Update: Encodable {
        let juz: [ProgressWire.Juz]
        let ring: Int
        let center: ProgressWire.Center
        let legend: [ProgressWire.Mark]
    }

    override init() {
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = .nonPersistent()
        view = WKWebView(frame: CGRect(x: 0, y: 0, width: 390, height: 470), configuration: configuration)
        super.init()
        view.isOpaque = false
        view.backgroundColor = .clear
        view.scrollView.backgroundColor = .clear
        view.scrollView.isScrollEnabled = false
        view.scrollView.bounces = false
        view.scrollView.contentInsetAdjustmentBehavior = .never
        view.scrollView.pinchGestureRecognizer?.isEnabled = false
        view.navigationDelegate = self
    }

    func load(_ html: String) {
        self.html = html
        loading = true
        view.loadHTMLString(html, baseURL: API.webURL(path: "/"))
    }

    func show(_ map: ProgressWire.Map) {
        guard map.artHtml != html else { return }
        let next = map.artHtml
        guard drawn, !loading, let data = try? JSONEncoder().encode(Update(juz: map.juz, ring: map.ring, center: map.center, legend: map.legend)),
              let json = String(data: data, encoding: .utf8) else { return load(next) }
        html = next
        Task {
            let redrawn = (try? await view.evaluateJavaScript("mbArtUpdate(\(json))")) as? Bool
            // Another unit has another number of marks: the page itself must change.
            if redrawn != true, html == next { load(next) }
        }
    }

    func webView(
        _ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
        decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void
    ) {
        // Only the page's own load passes; a juz (its link's `hizb`) is the app's to open, every other link goes nowhere.
        if action.navigationType == .linkActivated {
            decisionHandler(.cancel)
            let query = action.request.url.flatMap { URLComponents(url: $0, resolvingAgainstBaseURL: false) }?.queryItems
            if let hizb = query?.first(where: { $0.name == "hizb" })?.value.flatMap(Int.init) { onHizb?(hizb) }
            return
        }
        let url = action.request.url
        decisionHandler(url == API.webURL(path: "/") || url?.scheme == "about" ? .allow : .cancel)
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        loading = false
        Task {
            // The legend reflows once the school's fonts arrive: measure after them.
            let value = try? await webView.callAsyncJavaScript(
                "await document.fonts.ready; const n = document.querySelector('.progress-night'); return n ? Math.ceil(n.getBoundingClientRect().bottom) : 0;",
                contentWorld: .page
            )
            if let number = value as? NSNumber, number.doubleValue > 0 { height = CGFloat(number.doubleValue) }
            drawn = true
        }
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: any Error) { loading = false }
    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: any Error) { loading = false }
}

/// The artwork on screen: the map's night sky with a faint ring until the page has drawn, then the page.
struct ProgressArtView: View {
    let web: ProgressArtWeb
    let repetition: Bool
    @Environment(\.mbTheme) private var theme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var pulse = false

    var body: some View {
        ZStack {
            ProgressArtHost(web: web).opacity(web.drawn ? 1 : 0)
            if !web.drawn {
                RoundedRectangle(cornerRadius: theme.radius.panel)
                    .fill(ProgressArt.deep(repetition: repetition))
                    .overlay {
                        Circle().stroke(Color.white.opacity(pulse ? 0.14 : 0.06), lineWidth: 22)
                            .padding(Tokens.Space.s10)
                            .aspectRatio(1, contentMode: .fit)
                    }
                    .transition(.opacity)
                    .accessibilityHidden(true)
                    .onAppear {
                        guard !reduceMotion else { return }
                        withAnimation(.easeInOut(duration: 0.9).repeatForever(autoreverses: true)) { pulse = true }
                    }
            }
        }
        .frame(maxWidth: .infinity)
        // Until the page answers its own height, about the medallion's height on a phone.
        // shortcut: measured once per load, so a rotation keeps the portrait height until the next page load.
        .frame(height: web.height ?? 470)
        .animation(reduceMotion ? nil : .easeOut(duration: 0.25), value: web.drawn)
        .accessibilityIdentifier("progress.wheel")
    }
}

private struct ProgressArtHost: UIViewRepresentable {
    let web: ProgressArtWeb
    func makeUIView(context: Context) -> WKWebView { web.view }
    func updateUIView(_ view: WKWebView, context: Context) {}
}
