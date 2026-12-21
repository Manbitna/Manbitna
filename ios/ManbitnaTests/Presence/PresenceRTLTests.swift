import SwiftUI
import Testing
import UIKit
@testable import Manbitna

/// 038 T072 (iPhone half): the presence screens lay out right to left in Arabic. Each block is rendered at a
/// phone's width; in Arabic its content hugs the right edge, in English the left one.
@MainActor @Suite struct PresenceRTLTests {
    private static let width: CGFloat = 390

    /// The x range of the drawn pixels (alpha above zero) of `view` rendered in `language`.
    private func inkRange<V: View>(_ view: V, _ language: AppLanguage) throws -> ClosedRange<CGFloat> {
        let renderer = ImageRenderer(content: view
            .frame(width: Self.width, alignment: .leading)
            .appLanguage(language))
        renderer.scale = 1
        let image = try #require(renderer.cgImage)
        let w = image.width, h = image.height
        var pixels = [UInt8](repeating: 0, count: w * h * 4)
        let context = try #require(CGContext(
            data: &pixels, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ))
        context.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
        var minX = w, maxX = -1
        for y in 0..<h {
            for x in 0..<w where pixels[(y * w + x) * 4 + 3] > 0 {
                minX = min(minX, x)
                maxX = max(maxX, x)
            }
        }
        try #require(maxX >= minX, "nothing was drawn")
        return CGFloat(minX)...CGFloat(maxX)
    }

    private func header() throws -> PresenceHeader {
        PresenceHeader(detail: try PresenceTests.detail())
    }

    @Test func theRequestHeaderStartsOnTheRightInArabic() throws {
        let rtl = try inkRange(try header(), .ar)
        let ltr = try inkRange(try header(), .en)
        #expect(rtl.upperBound > Self.width - 40, "Arabic content hugs the right edge")
        #expect(ltr.lowerBound < 40, "English content hugs the left edge")
        #expect(rtl.lowerBound > ltr.lowerBound)
    }

    @Test func theSomeoneElseSheetAndHandOverFollowTheLanguage() throws {
        let detail = try PresenceTests.detail()
        for view in [AnyView(SomeoneElseSheet { _ in }), AnyView(HandoverSheet(detail: detail) { _ in })] {
            let rtl = try inkRange(view, .ar)
            #expect(rtl.upperBound > Self.width - 40)
        }
    }

    @Test func serverLabelsReadRightToLeft() {
        #expect(mbContentDirection(of: "قادمة · خلال 30 د", fallback: .leftToRight) == .rightToLeft)
        #expect(mbContentDirection(of: "سيأتي: يوسف بلقاسم (العم)", fallback: .leftToRight) == .rightToLeft)
    }
}
