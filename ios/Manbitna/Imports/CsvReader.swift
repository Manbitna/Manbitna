import Foundation

/// One row of the sheet as read. `rowNo` is the spreadsheet row number (1-based, blank rows count).
struct RawGridRow: Equatable, Sendable {
    let rowNo: Int
    let cells: [String]
}

struct ParsedSpreadsheet: Equatable, Sendable {
    /// `csv` or `xlsx` (`ImportBatchCreate.sourceFormat`).
    let format: String
    let header: [String]
    let rows: [RawGridRow]
}

/// CSV reader with exact parity to Android `CsvReader.kt` and `static/js/import.js` (002 research R10,
/// R15; 017 research R12). Strict UTF-8 (BOM kept by the decoder, stripped by `parseRows`) with a
/// Windows-1256 fallback, `,`, `;` or tab chosen from the header line, RFC 4180 quotes.
enum CsvReader {
    static let maxRows = 2000
    static let chunkSize = 50
    /// iOS-only safeguard: a roster is a few kilobytes; nothing near this is a real file.
    static let maxFileBytes = 20 * 1024 * 1024

    static func isXlsx(_ bytes: Data) -> Bool {
        bytes.count >= 2 && bytes[bytes.startIndex] == 0x50 && bytes[bytes.startIndex + 1] == 0x4B
    }

    /// Strict UTF-8, else Windows-1256 (what Excel writes for Arabic in a legacy "CSV").
    static func decode(_ bytes: Data) -> String {
        var scalars = String.UnicodeScalarView()
        var iterator = bytes.makeIterator()
        var decoder = UTF8()
        loop: while true {
            switch decoder.decode(&iterator) {
            case .scalarValue(let scalar): scalars.append(scalar)
            case .emptyInput: return String(scalars)
            case .error: break loop
            }
        }
        let encoding = CFStringConvertEncodingToNSStringEncoding(
            CFStringEncoding(CFStringEncodings.windowsArabic.rawValue)
        )
        return String(data: bytes, encoding: String.Encoding(rawValue: encoding))
            ?? String(data: bytes, encoding: .isoLatin1)
            ?? ""
    }

    static func parseRows(_ rawText: String) -> [RawGridRow] {
        var text = Array(rawText.unicodeScalars)
        if text.first == "\u{FEFF}" { text.removeFirst() }

        let head = text.prefix { $0 != "\r" && $0 != "\n" }
        var delimiter: Unicode.Scalar = ","
        var best = -1
        for candidate in [",", ";", "\t"] as [Unicode.Scalar] {
            let score = head.filter { $0 == candidate }.count + 1
            if score > best {
                best = score
                delimiter = candidate
            }
        }

        var out: [[String]] = []
        var row: [String] = []
        var field = String.UnicodeScalarView()
        var inQuotes = false
        var i = 0
        while i < text.count {
            let c = text[i]
            if inQuotes {
                if c != "\"" {
                    field.append(c)
                } else if i + 1 < text.count, text[i + 1] == "\"" {
                    field.append("\"")
                    i += 1
                } else {
                    inQuotes = false
                }
            } else if c == "\"", field.isEmpty {
                inQuotes = true
            } else if c == delimiter {
                row.append(String(field))
                field = String.UnicodeScalarView()
            } else if c == "\n" || c == "\r" {
                if c == "\r", i + 1 < text.count, text[i + 1] == "\n" { i += 1 }
                row.append(String(field))
                out.append(row)
                row = []
                field = String.UnicodeScalarView()
            } else {
                field.append(c)
            }
            i += 1
        }
        if !field.isEmpty || !row.isEmpty {
            row.append(String(field))
            out.append(row)
        }
        return out.enumerated().map { RawGridRow(rowNo: $0.offset + 1, cells: $0.element) }
    }

    /// Throws `ImportReadError.empty` when no row holds text.
    static func read(_ bytes: Data) throws -> ParsedSpreadsheet {
        let grid = parseRows(decode(bytes)).filter { $0.cells.contains { !$0.kotlinTrimmed.isEmpty } }
        return try spreadsheet(format: "csv", grid: grid)
    }

    /// XLSX when the file starts with `PK`, else CSV (Android `readAuto`).
    static func readAuto(_ bytes: Data) throws -> ParsedSpreadsheet {
        isXlsx(bytes) ? try XlsxReader.read(bytes) : try read(bytes)
    }

    /// `readAuto` plus the checks of `ImportWizardViewModel.onFilePicked`: at least one data row and
    /// at most `maxRows`. The error's `code` is what the wizard shows.
    static func readForImport(_ bytes: Data) throws -> ParsedSpreadsheet {
        guard bytes.count <= maxFileBytes else { throw ImportReadError.tooLarge }
        let parsed = try readAuto(bytes)
        if parsed.rows.isEmpty { throw ImportReadError.empty }
        if parsed.rows.count > maxRows { throw ImportReadError.tooLarge }
        return parsed
    }

    /// Header and rows from a grid whose blank rows are already removed; cells are trimmed.
    static func spreadsheet(format: String, grid: [RawGridRow]) throws -> ParsedSpreadsheet {
        guard let first = grid.first else { throw ImportReadError.empty }
        return ParsedSpreadsheet(
            format: format,
            header: first.cells.map(\.kotlinTrimmed),
            rows: grid.dropFirst().map { RawGridRow(rowNo: $0.rowNo, cells: $0.cells.map(\.kotlinTrimmed)) }
        )
    }
}

extension String {
    /// Kotlin `String.trim()`: drops leading and trailing whitespace, which includes no-break spaces.
    var kotlinTrimmed: String {
        let scalars = Array(unicodeScalars)
        var start = 0
        var end = scalars.count
        while start < end, scalars[start].isKotlinWhitespace { start += 1 }
        while end > start, scalars[end - 1].isKotlinWhitespace { end -= 1 }
        guard start > 0 || end < scalars.count else { return self }
        var view = String.UnicodeScalarView()
        view.append(contentsOf: scalars[start..<end])
        return String(view)
    }
}

extension Unicode.Scalar {
    fileprivate var isKotlinWhitespace: Bool {
        switch value {
        case 9...13, 0x1C...0x1F: return true
        default:
            switch properties.generalCategory {
            case .spaceSeparator, .lineSeparator, .paragraphSeparator: return true
            default: return false
            }
        }
    }
}
