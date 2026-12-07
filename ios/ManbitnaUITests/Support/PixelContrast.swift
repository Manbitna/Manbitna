import UIKit
import XCTest

/// Measures the contrast of an element on the screenshot: the most common colour in its frame is the ground, the
/// colour furthest from it in luminance (among those that cover a visible share) is the text. The accessibility
/// audit estimates the same thing, and over a patterned or translucent ground (the header band's lattice, a chip's
/// tinted track) it reports pairs that measure well above WCAG AA; a finding is dismissed only when this measure
/// is above AA (4.5:1, or 3:1 for large text), so a pair that is really too faint still fails.
enum PixelContrast {
    /// The contrast ratio of the text on the ground in `frame` (points of `window`), or nil when it cannot be read.
    static func ratio(of frame: CGRect, in screenshot: UIImage, window: CGRect) -> Double? {
        guard let image = screenshot.cgImage, window.width > 0 else { return nil }
        let scale = Double(image.width) / Double(window.width)
        let box = frame.intersection(window)
        guard !box.isNull, box.width >= 2, box.height >= 2 else { return nil }
        let rect = CGRect(x: box.minX * scale, y: box.minY * scale, width: box.width * scale, height: box.height * scale).integral
        guard let crop = image.cropping(to: rect) else { return nil }
        let width = crop.width, height = crop.height
        var pixels = [UInt8](repeating: 0, count: width * height * 4)
        let drawn = pixels.withUnsafeMutableBytes { buffer -> Bool in
            guard let context = CGContext(
                data: buffer.baseAddress, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
            ) else { return false }
            context.draw(crop, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        guard drawn else { return nil }

        // Colours in 5-bit buckets, with how many pixels each covers.
        // Every few pixels only: a few thousand are enough to tell the ground from the text.
        let step = max(1, Int((Double(width * height) / 4000).squareRoot()))
        var counts: [UInt32: Int] = [:]
        var sampled = 0
        for y in stride(from: 0, to: height, by: step) {
            for x in stride(from: 0, to: width, by: step) {
                let index = (y * width + x) * 4
                let key = UInt32(pixels[index] >> 3) << 10 | UInt32(pixels[index + 1] >> 3) << 5 | UInt32(pixels[index + 2] >> 3)
                counts[key, default: 0] += 1
                sampled += 1
            }
        }
        guard sampled > 0, let ground = counts.max(by: { $0.value < $1.value })?.key else { return nil }
        let total = Double(sampled)
        let groundLuminance = luminance(ground)
        // Text covers a few percent of its frame at least; stray anti-aliasing pixels do not count.
        let candidates = counts.filter { Double($0.value) / total >= 0.01 }.map { luminance($0.key) }
        guard let furthest = candidates.max(by: { contrast($0, groundLuminance) < contrast($1, groundLuminance) }) else { return nil }
        return contrast(furthest, groundLuminance)
    }

    private static func luminance(_ key: UInt32) -> Double {
        func channel(_ bucket: UInt32) -> Double {
            let value = (Double(bucket) * 8 + 4) / 255
            return value <= 0.03928 ? value / 12.92 : pow((value + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * channel(key >> 10 & 31) + 0.7152 * channel(key >> 5 & 31) + 0.0722 * channel(key & 31)
    }

    private static func contrast(_ a: Double, _ b: Double) -> Double {
        (max(a, b) + 0.05) / (min(a, b) + 0.05)
    }
}
