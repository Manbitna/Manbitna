import SwiftUI

// Port of Android `ui/components/Brand.kt` `MbMark` (009 component 27). Exact geometry of
// `brand/source/mark.svg` (viewBox 7 13 50 45).

/// #27 Mark variants (contracts/components.md).
enum MbMarkKind: Sendable, CaseIterable {
    case manbitna
    case school
    case logo
    case lockupAr
    case lockupLat
}

/// The book and the page lines of the mark, drawn in the SVG's own coordinates then scaled to the
/// rectangle they are given.
private struct MarkShape: Shape {
    enum Part { case book, pages }
    var part: Part

    func path(in rect: CGRect) -> Path {
        var path = Path()
        switch part {
        case .book:
            path.move(to: CGPoint(x: 7, y: 13))
            path.addCurve(to: CGPoint(x: 30.5, y: 23.1), control1: CGPoint(x: 16, y: 13), control2: CGPoint(x: 24.2, y: 17))
            path.addLine(to: CGPoint(x: 30.5, y: 28.2))
            path.addCurve(to: CGPoint(x: 21, y: 42), control1: CGPoint(x: 25.1, y: 31.7), control2: CGPoint(x: 21, y: 36.3))
            path.addLine(to: CGPoint(x: 21, y: 50.1))
            path.addCurve(to: CGPoint(x: 7, y: 46), control1: CGPoint(x: 16.9, y: 47.4), control2: CGPoint(x: 12.2, y: 46))
            path.addLine(to: CGPoint(x: 7, y: 13))
            path.closeSubpath()
            path.move(to: CGPoint(x: 57, y: 13))
            path.addCurve(to: CGPoint(x: 33.5, y: 23.1), control1: CGPoint(x: 48, y: 13), control2: CGPoint(x: 39.8, y: 17))
            path.addLine(to: CGPoint(x: 33.5, y: 28.2))
            path.addCurve(to: CGPoint(x: 43, y: 42), control1: CGPoint(x: 38.9, y: 31.7), control2: CGPoint(x: 43, y: 36.3))
            path.addLine(to: CGPoint(x: 43, y: 50.1))
            path.addCurve(to: CGPoint(x: 57, y: 46), control1: CGPoint(x: 47.1, y: 47.4), control2: CGPoint(x: 51.8, y: 46))
            path.addLine(to: CGPoint(x: 57, y: 13))
            path.closeSubpath()
        case .pages:
            path.move(to: CGPoint(x: 7, y: 50))
            path.addCurve(to: CGPoint(x: 21, y: 54.4), control1: CGPoint(x: 12.2, y: 50), control2: CGPoint(x: 16.9, y: 51.5))
            path.addLine(to: CGPoint(x: 21, y: 58))
            path.addCurve(to: CGPoint(x: 7, y: 53.6), control1: CGPoint(x: 16.9, y: 55.1), control2: CGPoint(x: 12.2, y: 53.6))
            path.addLine(to: CGPoint(x: 7, y: 50))
            path.closeSubpath()
            path.move(to: CGPoint(x: 57, y: 50))
            path.addCurve(to: CGPoint(x: 43, y: 54.4), control1: CGPoint(x: 51.8, y: 50), control2: CGPoint(x: 47.1, y: 51.5))
            path.addLine(to: CGPoint(x: 43, y: 58))
            path.addCurve(to: CGPoint(x: 57, y: 53.6), control1: CGPoint(x: 47.1, y: 55.1), control2: CGPoint(x: 51.8, y: 53.6))
            path.addLine(to: CGPoint(x: 57, y: 50))
            path.closeSubpath()
        }
        let transform = CGAffineTransform(scaleX: rect.width / 50, y: rect.height / 45).translatedBy(x: -7, y: -13)
        return path.applying(transform)
    }
}

/// The mark itself: the book in `bookColor`, the page lines in `pagesColor`, 0.9 as tall as wide.
/// It is the same drawing in either layout direction (a book is not mirrored).
struct MarkGlyph: View {
    var size: CGFloat
    var bookColor: Color
    var pagesColor: Color

    var body: some View {
        ZStack {
            MarkShape(part: .book).fill(bookColor)
            MarkShape(part: .pages).fill(pagesColor)
        }
        .frame(width: size, height: size * 0.9)
        .accessibilityHidden(true)
    }
}

/// #27 Mark · الشعار. Drawn in one colour (`main`) below 24 points so the page lines stay crisp (FR-003).
struct MbMark: View {
    let kind: MbMarkKind
    var size: CGFloat = 32
    var palette: Tokens.Palette?
    var contentDescription: String?
    /// The school's uploaded logo, for `.logo`; the school mark stands in until it loads.
    var logoContent: AnyView?
    var wordmarkText: String?

    @Environment(\.mbTheme) private var theme

    init(
        kind: MbMarkKind, size: CGFloat = 32, palette: Tokens.Palette? = nil, contentDescription: String? = nil,
        logoContent: AnyView? = nil, wordmarkText: String? = nil
    ) {
        self.kind = kind
        self.size = size
        self.palette = palette
        self.contentDescription = contentDescription
        self.logoContent = logoContent
        self.wordmarkText = wordmarkText
    }

    /// Below 24 points the page lines take the book's colour.
    static func isMono(size: CGFloat) -> Bool { size < 24 }

    var body: some View {
        let colors = theme.colors
        Group {
            switch kind {
            case .logo:
                ZStack {
                    if let logoContent {
                        logoContent
                    } else {
                        MarkGlyph(size: size, bookColor: colors.main, pagesColor: colors.second)
                    }
                }
                .frame(width: size, height: size)
            case .lockupAr, .lockupLat:
                let latin = kind == .lockupLat
                HStack(spacing: 8) {
                    MarkGlyph(size: size, bookColor: colors.ink, pagesColor: colors.ink)
                    // The brand's own wordmark, not a translatable sentence.
                    Text(verbatim: wordmarkText ?? (latin ? "Manbitna" : "مَنبِتنا"))
                        .mbText(theme.type.heading)
                        .foregroundStyle(colors.ink)
                }
                .environment(\.layoutDirection, latin ? .leftToRight : .rightToLeft)
            case .manbitna:
                MarkGlyph(size: size, bookColor: colors.ink, pagesColor: colors.ink)
            case .school:
                let resolved = palette.map { colors.isDark ? $0.dark : $0.light } ?? colors.palette
                MarkGlyph(
                    size: size, bookColor: resolved.main,
                    pagesColor: Self.isMono(size: size) ? resolved.main : resolved.second
                )
            }
        }
        .modifier(MarkAccessibility(description: contentDescription))
    }
}

private struct MarkAccessibility: ViewModifier {
    var description: String?

    func body(content: Content) -> some View {
        if let description, !description.isEmpty {
            content
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(description)
                .accessibilityAddTraits(.isImage)
        } else {
            content.accessibilityHidden(true)
        }
    }
}
