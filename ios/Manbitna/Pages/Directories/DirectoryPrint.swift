import Directories018
import QuickLook
import SwiftUI

/// Printing a directory (018 FR-007, 017 FR-039, 045): the PDF the web opens, shown in Quick Look, which prints,
/// saves and shares it.
protocol DirectoryPrinting: Sendable {
    func document() async throws(APIError) -> Data
}

struct StudentDirectoryPrint: DirectoryPrinting {
    let api: API
    let membershipId: String
    let query: String
    let status: String
    let attention: String?

    func document() async throws(APIError) -> Data {
        let (client, id) = (api.directories, membershipId)
        let (q, status, attention) = (query.isEmpty ? nil : query, self.status == "current" ? nil : self.status, attention)
        return try await API.run {
            let body = try await client.printStudentDirectory(
                path: .init(membershipId: id), query: .init(q: q, status: status, attention: attention)
            ).ok.body.pdf
            return try await Data(collecting: body, upTo: 16 << 20)
        }
    }
}

struct StaffDirectoryPrint: DirectoryPrinting {
    let api: API
    let membershipId: String
    let employees: Bool
    let query: String

    func document() async throws(APIError) -> Data {
        let (client, id, employees) = (api.directories, membershipId, employees)
        let q = query.isEmpty ? nil : query
        return try await API.run {
            let body = try await client.printStaffDirectory(
                path: .init(membershipId: id), query: .init(directory: employees ? .employees : .teachers, q: q)
            ).ok.body.pdf
            return try await Data(collecting: body, upTo: 16 << 20)
        }
    }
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

/// The print action of a directory's toolbar, for the office.
struct DirectoryPrintButton: View {
    @Bindable var model: DirectoryPrintModel
    let source: () -> any DirectoryPrinting
    let title: String

    @Environment(\.l10n) private var l10n

    var body: some View {
        MbIconButton(icon: "printer", label: l10n.t("directory-print-action")) {
            Task { await model.run(source(), title: title) }
        }
        .disabled(model.busy)
        .quickLookPreview($model.document)
    }
}
