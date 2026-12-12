import Directories018
import SwiftUI

/// Printing a directory (018 FR-007, 017 FR-039): the school renders the same document the web prints (its name, a
/// title, at most 100 rows) and the iPhone hands it to the system print sheet, which also saves it as a PDF or shares it.
protocol DirectoryPrinting: Sendable {
    func document() async throws(APIError) -> String
}

struct StudentDirectoryPrint: DirectoryPrinting {
    let api: API
    let membershipId: String
    let query: String
    let status: String
    let attention: String?

    func document() async throws(APIError) -> String {
        let (client, id) = (api.directories, membershipId)
        let (q, status, attention) = (query.isEmpty ? nil : query, self.status == "current" ? nil : self.status, attention)
        return try await API.run {
            let body = try await client.printStudentDirectory(
                path: .init(membershipId: id), query: .init(q: q, status: status, attention: attention)
            ).ok.body.html
            return try await String(collecting: body, upTo: 4 << 20)
        }
    }
}

struct StaffDirectoryPrint: DirectoryPrinting {
    let api: API
    let membershipId: String
    let employees: Bool
    let query: String

    func document() async throws(APIError) -> String {
        let (client, id, employees) = (api.directories, membershipId, employees)
        let q = query.isEmpty ? nil : query
        return try await API.run {
            let body = try await client.printStaffDirectory(
                path: .init(membershipId: id), query: .init(directory: employees ? .employees : .teachers, q: q)
            ).ok.body.html
            return try await String(collecting: body, upTo: 4 << 20)
        }
    }
}

@MainActor @Observable
final class DirectoryPrintModel {
    private(set) var busy = false
    private(set) var failure: APIError?

    /// Fetches the document and opens the print sheet; the answer is read once, never kept.
    func print(_ source: any DirectoryPrinting, title: String) async {
        guard !busy else { return }
        busy = true
        failure = nil
        defer { busy = false }
        do {
            let html = try await source.document()
            PrintDocument.printHTML(html, baseURL: nil, jobName: title)
        } catch {
            if !Task.isCancelled { failure = error }
        }
    }
}

/// The print action of a directory's toolbar, for the office.
struct DirectoryPrintButton: View {
    let model: DirectoryPrintModel
    let source: () -> any DirectoryPrinting
    let title: String

    @Environment(\.l10n) private var l10n

    var body: some View {
        MbIconButton(icon: "printer", label: l10n.t("directory-print-action")) {
            Task { await model.print(source(), title: title) }
        }
        .disabled(model.busy)
    }
}
