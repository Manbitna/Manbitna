import Compression
import Foundation

/// Why a spreadsheet could not be read. Android throws `IllegalArgumentException` for each of these
/// and its wizard shows `import_unreadable`; `tooLarge` is its `import_too_large`.
enum ImportReadError: Error, Equatable {
    /// No row holds any text.
    case empty
    /// Not a ZIP, or the ZIP is damaged (bad offsets, bad CRC, short data).
    case invalidArchive
    /// Encrypted entry, ZIP64, or a compression method other than stored and deflate.
    case unsupportedArchive
    /// A part the first sheet needs is missing or malformed (`xl/workbook.xml`, its relationships, the sheet).
    case missingPart(String)
    /// The sheet is not well-formed XML.
    case invalidXML
    /// More data rows than `CsvReader.maxRows`, or a file or sheet past the safety caps.
    case tooLarge

    /// The code Android's wizard shows (`ImportWizardViewModel.onFilePicked`).
    var code: String {
        self == .tooLarge ? "import_too_large" : "import_unreadable"
    }
}

/// A read-only ZIP over the central directory (research R12): stored and deflate entries, no
/// encryption, no ZIP64. Deflate goes through `Compression` (`COMPRESSION_ZLIB` is raw DEFLATE, no
/// zlib header, which is what ZIP stores).
struct ZipArchive: Sendable {
    /// Nothing a roster needs comes near these caps, so a crafted archive cannot make the phone
    /// allocate without bound. Android has no such cap (iOS-only safeguard).
    static let maxEntryBytes = 64 * 1024 * 1024
    static let maxEntries = 4096

    struct Entry: Sendable {
        let name: String
        let method: UInt16
        let crc32: UInt32
        let compressedSize: Int
        let uncompressedSize: Int
        let localHeaderOffset: Int
    }

    private let bytes: Data
    /// Last entry wins when a name repeats, like Android's `LinkedHashMap` in `unzip`.
    let entries: [String: Entry]

    init(_ data: Data) throws {
        // Re-based copy so every index below starts at zero.
        bytes = Data(data)
        let count = bytes.count
        guard count >= 22 else { throw ImportReadError.invalidArchive }

        // End of central directory: signature 0x06054b50, within the last 22 + 65535 bytes.
        let lowest = max(0, count - 22 - 65_535)
        var eocd = -1
        var i = count - 22
        while i >= lowest {
            if bytes.le32(i) == 0x0605_4B50 {
                eocd = i
                break
            }
            i -= 1
        }
        guard eocd >= 0 else { throw ImportReadError.invalidArchive }

        let total = Int(bytes.le16(eocd + 10))
        let directorySize = Int(bytes.le32(eocd + 12))
        let directoryOffset = Int(bytes.le32(eocd + 16))
        if total == 0xFFFF || directorySize == 0xFFFF_FFFF || directoryOffset == 0xFFFF_FFFF {
            throw ImportReadError.unsupportedArchive
        }
        guard total <= Self.maxEntries else { throw ImportReadError.tooLarge }
        guard directoryOffset + directorySize <= eocd else { throw ImportReadError.invalidArchive }

        var found: [String: Entry] = [:]
        var cursor = directoryOffset
        for _ in 0..<total {
            guard cursor + 46 <= count, bytes.le32(cursor) == 0x0201_4B50 else {
                throw ImportReadError.invalidArchive
            }
            let flags = bytes.le16(cursor + 8)
            let method = bytes.le16(cursor + 10)
            let crc = bytes.le32(cursor + 16)
            let compressed = bytes.le32(cursor + 20)
            let uncompressed = bytes.le32(cursor + 24)
            let nameLength = Int(bytes.le16(cursor + 28))
            let extraLength = Int(bytes.le16(cursor + 30))
            let commentLength = Int(bytes.le16(cursor + 32))
            let offset = bytes.le32(cursor + 42)
            let next = cursor + 46 + nameLength + extraLength + commentLength
            guard next <= count else { throw ImportReadError.invalidArchive }

            let nameBytes = bytes.subdata(in: (cursor + 46)..<(cursor + 46 + nameLength))
            let name = String(decoding: nameBytes, as: UTF8.self)
            cursor = next

            if name.hasSuffix("/") { continue }
            // Bit 0: encrypted. Bit 6: strong encryption.
            if flags & 0x0041 != 0 { throw ImportReadError.unsupportedArchive }
            if compressed == 0xFFFF_FFFF || uncompressed == 0xFFFF_FFFF || offset == 0xFFFF_FFFF {
                throw ImportReadError.unsupportedArchive
            }
            found[name] = Entry(
                name: name,
                method: method,
                crc32: crc,
                compressedSize: Int(compressed),
                uncompressedSize: Int(uncompressed),
                localHeaderOffset: Int(offset)
            )
        }
        guard !found.isEmpty else { throw ImportReadError.invalidArchive }
        entries = found
    }

    func contains(_ name: String) -> Bool {
        entries[name] != nil
    }

    /// The decompressed bytes of `name`, or nil when the archive has no such entry. The size and CRC
    /// in the central directory must match what was read.
    func data(for name: String) throws -> Data? {
        guard let entry = entries[name] else { return nil }
        guard entry.uncompressedSize <= Self.maxEntryBytes else { throw ImportReadError.tooLarge }

        let header = entry.localHeaderOffset
        guard header + 30 <= bytes.count, bytes.le32(header) == 0x0403_4B50 else {
            throw ImportReadError.invalidArchive
        }
        let start = header + 30 + Int(bytes.le16(header + 26)) + Int(bytes.le16(header + 28))
        let end = start + entry.compressedSize
        guard end <= bytes.count else { throw ImportReadError.invalidArchive }
        let payload = bytes.subdata(in: start..<end)

        let output: Data
        switch entry.method {
        case 0:
            output = payload
        case 8:
            output = try Self.inflate(payload, expected: entry.uncompressedSize)
        default:
            throw ImportReadError.unsupportedArchive
        }
        guard output.count == entry.uncompressedSize, Self.crc32(output) == entry.crc32 else {
            throw ImportReadError.invalidArchive
        }
        return output
    }

    private static func inflate(_ payload: Data, expected: Int) throws -> Data {
        if expected == 0 { return Data() }
        guard !payload.isEmpty else { throw ImportReadError.invalidArchive }
        var output = Data(count: expected)
        let written = output.withUnsafeMutableBytes { destination -> Int in
            payload.withUnsafeBytes { source -> Int in
                guard let destinationBase = destination.bindMemory(to: UInt8.self).baseAddress,
                      let sourceBase = source.bindMemory(to: UInt8.self).baseAddress
                else { return 0 }
                return compression_decode_buffer(
                    destinationBase, expected, sourceBase, payload.count, nil, COMPRESSION_ZLIB
                )
            }
        }
        guard written == expected else { throw ImportReadError.invalidArchive }
        return output
    }

    private static let crcTable: [UInt32] = (0..<256).map { index in
        var value = UInt32(index)
        for _ in 0..<8 {
            value = value & 1 == 1 ? (value >> 1) ^ 0xEDB8_8320 : value >> 1
        }
        return value
    }

    static func crc32(_ data: Data) -> UInt32 {
        var crc: UInt32 = 0xFFFF_FFFF
        for byte in data {
            crc = crcTable[Int((crc ^ UInt32(byte)) & 0xFF)] ^ (crc >> 8)
        }
        return crc ^ 0xFFFF_FFFF
    }
}

extension Data {
    fileprivate func le16(_ offset: Int) -> UInt16 {
        UInt16(self[offset]) | UInt16(self[offset + 1]) << 8
    }

    fileprivate func le32(_ offset: Int) -> UInt32 {
        UInt32(self[offset]) | UInt32(self[offset + 1]) << 8
            | UInt32(self[offset + 2]) << 16 | UInt32(self[offset + 3]) << 24
    }
}
