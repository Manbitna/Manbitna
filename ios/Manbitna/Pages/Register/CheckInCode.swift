import CoreImage.CIFilterBuiltins
import CryptoKit
import Foundation

/// The teacher's changing code (feature 020, research R1): `MB1.T.<session>.<teacher>.<step>.<mac>`, made
/// offline from the key sent with the register. Held to `crates/domain/tests/fixtures/check_in_vectors.json`.
enum CheckInCode {
    static let stepSeconds = 10
    private static let macBytes = 10

    static func step(unixSeconds: Int) -> Int { unixSeconds / stepSeconds }

    static func phone(key: Data, session: UUID, teacher: UUID, unixSeconds: Int) -> String {
        let step = step(unixSeconds: unixSeconds)
        let sessionBytes = bytes(session)
        var message = Data("phone".utf8)
        message.append(sessionBytes)
        message.append(withUnsafeBytes(of: Int64(step).bigEndian) { Data($0) })
        let mac = Data(HMAC<SHA256>.authenticationCode(for: message, using: SymmetricKey(data: key)).prefix(macBytes))
        return "MB1.T.\(base64URL(sessionBytes)).\(base64URL(bytes(teacher))).\(step).\(base64URL(mac))"
    }

    /// The QR at one point per module; the view scales it up without interpolation.
    static func image(_ text: String) -> CGImage? {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(text.utf8)
        filter.correctionLevel = "M"
        guard let output = filter.outputImage else { return nil }
        return CIContext().createCGImage(output, from: output.extent)
    }

    private static func bytes(_ id: UUID) -> Data { withUnsafeBytes(of: id.uuid) { Data($0) } }

    private static func base64URL(_ data: Data) -> String {
        data.base64EncodedString()
            .replacingOccurrences(of: "+", with: "-")
            .replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: "=", with: "")
    }
}
