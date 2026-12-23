import QuickLook
import SwiftUI

/// Printing a directory (018 FR-007, 017 FR-039, 045): the PDF the web opens, shown in Quick Look, which prints,
/// saves and shares it.
protocol DirectoryPrinting: Sendable {
    func document() async throws(APIError) -> Data
}

@MainActor @Observable
final class DirectoryPrintModel {
    private(set) var busy = false
    private(set) var failure: APIError?
    var document: URL? { didSet { PrintedPDF.discard(oldValue) } }

    /// Fetches the PDF and opens it; the answer is read once and deleted when the preview closes.
    func run(_ source: any DirectoryPrinting, title: String) async {
        guard !busy else { return }
        busy = true
        failure = nil
        defer { busy = false }
        do {
            document = try PrintedPDF.write(await source.document(), name: title)
        } catch let error as APIError {
            if !Task.isCancelled { failure = error }
        } catch {
            // The temporary file could not be written (a full phone): the button stays usable.
        }
    }
}

/// The preview needs a file: written to the temporary folder, protected, and removed once it closes.
enum PrintedPDF {
    static func write(_ data: Data, name: String) throws -> URL {
        let safe = name.replacingOccurrences(of: "/", with: "-")
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("\(safe).pdf")
        try data.write(to: url, options: [.atomic, .completeFileProtection])
        return url
    }

    static func discard(_ url: URL?) {
        if let url { try? FileManager.default.removeItem(at: url) }
    }
}
