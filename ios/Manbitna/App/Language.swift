import SwiftUI
import UIKit

/// The person's one effective language (015 FR-037), as Android's `ContextViewModel.effectiveLanguage`:
/// their preferred language, else the school's, else Arabic. Never the phone's language (research R10).
enum AppLanguage: String, CaseIterable, Sendable {
    case ar, fr, en

    init(preferred: String?, school: String?) {
        self = preferred.flatMap(AppLanguage.init(rawValue:)) ?? school.flatMap(AppLanguage.init(rawValue:)) ?? .ar
    }

    var layoutDirection: LayoutDirection { self == .ar ? .rightToLeft : .leftToRight }
    var locale: Locale { Locale(identifier: rawValue) }
}

/// Strings from the generated `Localizable.xcstrings` (one Fluent catalog, constitution I), looked up
/// in the effective language's `.lproj` rather than the phone's preferred one.
struct L10n: Sendable {
    let language: AppLanguage
    private let bundle: Bundle

    init(_ language: AppLanguage, bundle: Bundle = .main) {
        self.language = language
        self.bundle = bundle.path(forResource: language.rawValue, ofType: "lproj").flatMap(Bundle.init(path:)) ?? bundle
    }

    /// The message for a Fluent id (`sign-in-title`). Placeholders are positional (`%1$@`, `%1$lld`)
    /// in Fluent's order; plural variants resolve with the effective language's rules.
    func t(_ key: String, _ args: any CVarArg...) -> String {
        let format = bundle.localizedString(forKey: key, value: nil, table: nil)
        guard !args.isEmpty else { return format }
        return ordered(String(format: format, locale: language.locale, arguments: args), format)
    }

    /// A sentence that begins with an argument has no strong character before it: the formatter isolates the
    /// argument, and the line took the order of the last one («رنا زيتوني :الأم»). Numbers and ids alone keep theirs.
    private func ordered(_ text: String, _ format: String) -> String {
        guard language == .ar, format.hasPrefix("%"),
              text.unicodeScalars.contains(where: { (0x0620...0x064A).contains($0.value) }) else { return text }
        return "\u{200F}" + text
    }
}

private struct L10nKey: EnvironmentKey {
    static let defaultValue = L10n(.ar)
}

extension EnvironmentValues {
    var l10n: L10n {
        get { self[L10nKey.self] }
        set { self[L10nKey.self] = newValue }
    }
}

extension View {
    /// Applies the effective language to strings, formatting and layout direction, including the
    /// UIKit-backed chrome (navigation bars, sheets and the edge back swipe), which follows
    /// `semanticContentAttribute` rather than the SwiftUI environment.
    func appLanguage(_ language: AppLanguage) -> some View {
        environment(\.l10n, L10n(language))
            .environment(\.locale, language.locale)
            .environment(\.layoutDirection, language.layoutDirection)
            .onAppear { UIKitDirection.apply(language) }
            .onChange(of: language) { _, new in UIKitDirection.apply(new) }
    }
}

@MainActor
enum UIKitDirection {
    static func apply(_ language: AppLanguage) {
        let attribute: UISemanticContentAttribute = language == .ar ? .forceRightToLeft : .forceLeftToRight
        UIView.appearance().semanticContentAttribute = attribute
        UINavigationBar.appearance().semanticContentAttribute = attribute
        for scene in UIApplication.shared.connectedScenes.compactMap({ $0 as? UIWindowScene }) {
            for window in scene.windows { setDirection(attribute, in: window) }
        }
    }

    private static func setDirection(_ attribute: UISemanticContentAttribute, in view: UIView) {
        view.semanticContentAttribute = attribute
        if let bar = view as? UINavigationBar { bar.semanticContentAttribute = attribute }
        view.subviews.forEach { setDirection(attribute, in: $0) }
    }
}
