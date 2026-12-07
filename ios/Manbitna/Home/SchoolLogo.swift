import ImageIO
import SwiftUI
import UIKit
import WebKit

/// The school's uploaded logo, ready to draw (Android `SchoolLogo`).
enum SchoolLogo: Sendable {
    /// A PNG or WebP, already reduced to what the header needs.
    case raster(UIImage)
    /// An SVG the school validated on upload; drawn in an isolated web view.
    case svg(Data)
}

/// Loads a school's logo from the school's public `/logos/` route (no session needed). A logo's key is never
/// reused, so the answer is cached by the URL cache; a missing, oversized or unreadable logo is nil and the
/// school mark stays in the header.
enum SchoolLogoLoader {
    static let maxBytes = 512 * 1024
    /// 36 points at three times the density, with some room.
    private static let thumbnailPixels = 144

    /// The logo path only when it belongs to this school, as Android accepts it.
    static func path(reference: String?, schoolId: String) -> String? {
        guard let reference, reference.hasPrefix("/logos/\(schoolId)-"),
              reference.wholeMatch(of: /\/logos\/[0-9a-f-]{36}-[0-9a-f]{16}\.(png|webp|svg)/) != nil
        else { return nil }
        return reference
    }

    /// The server's address without the API path: logos are served beside it, not under it.
    static var origin: URL? {
        var parts = URLComponents(url: API.configuredBaseURL, resolvingAgainstBaseURL: false)
        parts?.path = ""
        return parts?.url
    }

    private static let session: URLSession = {
        let configuration = URLSessionConfiguration.default
        configuration.httpCookieStorage = nil
        configuration.timeoutIntervalForRequest = 20
        configuration.waitsForConnectivity = false
        return URLSession(configuration: configuration)
    }()

    static func load(path: String, origin: URL? = SchoolLogoLoader.origin) async -> SchoolLogo? {
        guard let origin, let url = URL(string: path, relativeTo: origin)?.absoluteURL else { return nil }
        guard let (data, response) = try? await session.data(from: url),
              let status = (response as? HTTPURLResponse)?.statusCode, (200..<300).contains(status),
              data.count <= maxBytes
        else { return nil }
        if path.hasSuffix(".svg") { return .svg(data) }
        return thumbnail(data).map(SchoolLogo.raster)
    }

    private static func thumbnail(_ data: Data) -> UIImage? {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil) else { return nil }
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: thumbnailPixels,
        ]
        return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary).map { UIImage(cgImage: $0) }
    }
}

/// Draws a loaded logo to fill its frame (the header's mark slot). Decorative: the school's name is
/// beside it.
struct SchoolLogoView: View {
    let logo: SchoolLogo

    var body: some View {
        switch logo {
        case .raster(let image):
            Image(uiImage: image).resizable().scaledToFit().accessibilityHidden(true)
        case .svg(let data):
            IsolatedSVG(data: data).accessibilityHidden(true)
        }
    }
}

/// An SVG shown as an image of its own: no script, no network, no navigation, no touches.
private struct IsolatedSVG: UIViewRepresentable {
    let data: Data

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeUIView(context: Context) -> WKWebView {
        let configuration = WKWebViewConfiguration()
        configuration.defaultWebpagePreferences.allowsContentJavaScript = false
        configuration.websiteDataStore = .nonPersistent()
        let view = WKWebView(frame: .zero, configuration: configuration)
        view.navigationDelegate = context.coordinator
        view.isOpaque = false
        view.backgroundColor = .clear
        view.scrollView.isScrollEnabled = false
        view.scrollView.backgroundColor = .clear
        view.isUserInteractionEnabled = false
        view.isAccessibilityElement = false
        return view
    }

    func updateUIView(_ view: WKWebView, context: Context) {
        guard context.coordinator.loaded != data else { return }
        context.coordinator.loaded = data
        let html = """
            <meta name="viewport" content="width=device-width, initial-scale=1">
            <body style="margin:0;background:transparent">
            <img src="data:image/svg+xml;base64,\(data.base64EncodedString())" \
            style="position:fixed;inset:0;width:100%;height:100%;object-fit:contain">
            """
        view.loadHTMLString(html, baseURL: nil)
    }

    final class Coordinator: NSObject, WKNavigationDelegate {
        var loaded: Data?

        func webView(
            _ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
            decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void
        ) {
            // Only the page loaded from the string above; a link or redirect goes nowhere.
            decisionHandler(action.navigationType == .other ? .allow : .cancel)
        }
    }
}
