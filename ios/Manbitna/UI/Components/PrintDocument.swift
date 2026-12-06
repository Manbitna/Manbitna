import SwiftUI
import UIKit
import WebKit

// Port of Android `ui/components/PrintDocument.kt` (009 component 32): the server-rendered document
// (receipt, statement, month-end summary) goes to the system print sheet. There is no separate
// layout: one HTML print stylesheet serves web, Android and iPhone.

/// The paper a document is printed on. The system sheet offers the printer's own sizes; this picks
/// the closest.
enum MbPrintMedia: Sendable, CaseIterable {
    case a4
    case a5

    /// Size in points (1/72 inch).
    var size: CGSize {
        switch self {
        case .a4: CGSize(width: 595, height: 842)
        case .a5: CGSize(width: 420, height: 595)
        }
    }

    /// The index of the offered paper closest to this size, nil when none is offered.
    func closest(in offered: [CGSize]) -> Int? {
        offered.indices.min { distance(offered[$0]) < distance(offered[$1]) }
    }

    private func distance(_ other: CGSize) -> CGFloat {
        abs(other.width - size.width) + abs(other.height - size.height)
    }
}

/// Opens a printable document in the system print sheet: scripts off, no file access, greyscale
/// (a receipt must read on a black-and-white printer).
enum PrintDocument {
    @MainActor
    static func printURL(_ url: URL, jobName: String, headers: [String: String] = [:], media: MbPrintMedia = .a4) {
        var request = URLRequest(url: url)
        request.allHTTPHeaderFields = headers
        PrintJob.start(jobName: jobName, media: media) { $0.load(request) }
    }

    @MainActor
    static func printHTML(_ html: String, baseURL: URL?, jobName: String, media: MbPrintMedia = .a4) {
        PrintJob.start(jobName: jobName, media: media) { $0.loadHTMLString(html, baseURL: baseURL) }
    }
}

/// One print job: loads the page, then hands it to the print sheet. It keeps itself alive until the
/// sheet closes or the page fails to load.
@MainActor
private final class PrintJob: NSObject, WKNavigationDelegate, UIPrintInteractionControllerDelegate {
    private static var running: [ObjectIdentifier: PrintJob] = [:]

    private let jobName: String
    private let media: MbPrintMedia
    private let webView: WKWebView

    private init(jobName: String, media: MbPrintMedia) {
        self.jobName = jobName
        self.media = media
        let configuration = WKWebViewConfiguration()
        configuration.defaultWebpagePreferences.allowsContentJavaScript = false
        configuration.websiteDataStore = .nonPersistent()
        webView = WKWebView(frame: CGRect(x: 0, y: 0, width: media.size.width, height: media.size.height), configuration: configuration)
        super.init()
        webView.navigationDelegate = self
    }

    static func start(jobName: String, media: MbPrintMedia, load: (WKWebView) -> WKNavigation?) {
        guard UIPrintInteractionController.isPrintingAvailable else { return }
        let job = PrintJob(jobName: jobName, media: media)
        running[ObjectIdentifier(job)] = job
        _ = load(job.webView)
    }

    private func finish() {
        Self.running[ObjectIdentifier(self)] = nil
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        let info = UIPrintInfo.printInfo()
        info.jobName = jobName
        info.outputType = .grayscale
        let controller = UIPrintInteractionController.shared
        controller.printInfo = info
        controller.printFormatter = webView.viewPrintFormatter()
        controller.delegate = self
        controller.present(animated: true) { [self] _, _, _ in finish() }
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: any Error) {
        finish()
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: any Error) {
        finish()
    }

    func printInteractionController(_ controller: UIPrintInteractionController, choosePaper paperList: [UIPrintPaper]) -> UIPrintPaper {
        let index = media.closest(in: paperList.map(\.paperSize)) ?? 0
        return paperList[index]
    }
}

/// #32 Printable document · مستند للطباعة, the button that opens `documentURL` in the print sheet.
struct MbPrintDocumentButton: View {
    let documentURL: URL
    let jobName: String
    let label: String
    var headers: [String: String] = [:]
    var media: MbPrintMedia = .a4

    init(documentURL: URL, jobName: String, label: String, headers: [String: String] = [:], media: MbPrintMedia = .a4) {
        self.documentURL = documentURL
        self.jobName = jobName
        self.label = label
        self.headers = headers
        self.media = media
    }

    var body: some View {
        MbButton(label, variant: .secondary, icon: "printer") {
            PrintDocument.printURL(documentURL, jobName: jobName, headers: headers, media: media)
        }
    }
}

typealias MbPrintableDocument = MbPrintDocumentButton
