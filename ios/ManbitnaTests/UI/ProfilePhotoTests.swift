import ImageIO
import UIKit
import XCTest
@testable import Manbitna

final class ProfilePhotoTests: XCTestCase {
    private func solidImage(width: Int, height: Int, orientation: UIImage.Orientation = .up) -> UIImage {
        let format = UIGraphicsImageRendererFormat.default()
        format.opaque = true
        format.scale = 1
        let base = UIGraphicsImageRenderer(size: CGSize(width: width, height: height), format: format).image { ctx in
            UIColor.systemTeal.setFill()
            ctx.fill(CGRect(x: 0, y: 0, width: width, height: height))
        }
        guard let cg = base.cgImage else { fatalError("missing cgImage") }
        return UIImage(cgImage: cg, scale: 1, orientation: orientation)
    }

    func testEncodeResizesLargeImageWithinBounds() throws {
        let large = solidImage(width: 1200, height: 800)
        let encoded = try XCTUnwrap(MbProfilePhotoPicker.encode(large))
        let bytes = try XCTUnwrap(Data(base64Encoded: encoded))
        XCTAssertLessThanOrEqual(bytes.count, 96 * 1024)

        let source = try XCTUnwrap(CGImageSourceCreateWithData(bytes as CFData, nil))
        let image = try XCTUnwrap(CGImageSourceCreateImageAtIndex(source, 0, nil))
        XCTAssertEqual(image.width, 384)
        XCTAssertEqual(image.height, 256)
    }

    func testEncodeNormalizesRotatedPortraitOrientation() throws {
        // Backing pixels are landscape (1000x500) with .right orientation -> upright portrait (500x1000) -> 192x384.
        let rotated = solidImage(width: 1000, height: 500, orientation: .right)
        let encoded = try XCTUnwrap(MbProfilePhotoPicker.encode(rotated))
        let bytes = try XCTUnwrap(Data(base64Encoded: encoded))
        XCTAssertLessThanOrEqual(bytes.count, 96 * 1024)

        let source = try XCTUnwrap(CGImageSourceCreateWithData(bytes as CFData, nil))
        let image = try XCTUnwrap(CGImageSourceCreateImageAtIndex(source, 0, nil))
        XCTAssertEqual(image.width, 192)
        XCTAssertEqual(image.height, 384)
    }
}
