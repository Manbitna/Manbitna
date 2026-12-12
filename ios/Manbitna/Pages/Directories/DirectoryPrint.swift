import Directories018
import SwiftUI

/// Printing a directory (018 FR-007, 017 FR-039): the school renders the same document the web prints (its name, a
/// title, at most 100 rows) and the iPhone hands it to the system print sheet, which also saves it as a PDF or shares it.
protocol DirectoryPrinting: Sendable {
    func document(cursor: String?) async throws(APIError) -> String
}

struct StudentDirectoryPrint: DirectoryPrinting {
    let api: API
    let membershipId: String
    let query: String
    let status: String
    let attention: String?

    func document(cursor: String?) async throws(APIError) -> String {
        let (client, id) = (api.directories, membershipId)
        let (q, status, attention) = (query.isEmpty ? nil : query, self.status == "current" ? nil : self.status, attention)
        return try await API.run {
            let body = try await client.printStudentDirectory(
                path: .init(membershipId: id), query: .init(q: q, status: status, attention: attention, cursor: cursor)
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

    func document(cursor: String?) async throws(APIError) -> String {
        let (client, id, employees) = (api.directories, membershipId, employees)
        let q = query.isEmpty ? nil : query
        return try await API.run {
            let body = try await client.printStaffDirectory(
                path: .init(membershipId: id), query: .init(directory: employees ? .employees : .teachers, q: q, cursor: cursor)
            ).ok.body.html
            return try await String(collecting: body, upTo: 4 << 20)
        }
    }
}

@MainActor @Observable
final class DirectoryPrintModel {
    private(set) var busy = false
    private(set) var failure: APIError?
    /// The continuation of a list longer than one document (100 rows): the next batch is offered after the sheet.
    private(set) var next: String?
    var offersNext: Bool {
        get { next != nil && !busy }
        set { if !newValue { next = nil } }
    }
    private var source: (any DirectoryPrinting)?
    private var title = ""

    /// Fetches the document and opens the print sheet; the answer is read once, never kept.
    func run(_ source: any DirectoryPrinting, title: String, cursor: String? = nil) async {
        guard !busy else { return }
        busy = true
        failure = nil
        next = nil
        defer { busy = false }
        do {
            let html = try await source.document(cursor: cursor)
            self.source = source
            self.title = title
            next = Self.continuation(in: html)
            PrintDocument.printHTML(html, baseURL: nil, jobName: title)
        } catch {
            if !Task.isCancelled { failure = error }
        }
    }

    func printNext() async {
        guard let source, let cursor = next else { return }
        await run(source, title: title, cursor: cursor)
    }

    /// The document's hidden `cursor` field (018 contract): present only when more rows follow.
    nonisolated static func continuation(in html: String) -> String? {
        guard let match = html.firstMatch(of: /name="cursor"\s+value="([^"]*)"/) else { return nil }
        let value = String(match.1)
            .replacingOccurrences(of: "&quot;", with: "\"").replacingOccurrences(of: "&#x2f;", with: "/")
            .replacingOccurrences(of: "&#x3d;", with: "=").replacingOccurrences(of: "&amp;", with: "&")
        return value.isEmpty ? nil : value
    }
}

extension View {
    /// After a document of a longer list, asks whether to print the next batch.
    func directoryPrintNext(_ model: DirectoryPrintModel) -> some View {
        modifier(DirectoryPrintNext(model: model))
    }
}

private struct DirectoryPrintNext: ViewModifier {
    @Bindable var model: DirectoryPrintModel
    @Environment(\.l10n) private var l10n

    func body(content: Content) -> some View {
        content.alert(l10n.t("directory-print-next"), isPresented: $model.offersNext) {
            Button(l10n.t("directory-print-next")) { Task { await model.printNext() } }
            Button(l10n.t("action-cancel"), role: .cancel) {}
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
            Task { await model.run(source(), title: title) }
        }
        .disabled(model.busy)
    }
}
