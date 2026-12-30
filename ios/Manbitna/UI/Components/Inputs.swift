import SwiftUI
import UIKit

// Port of Android `ui/components/Inputs.kt` (009 components 4 to 8). The field message (#40) and the
// file picker (#41) live in their own files.

/// Converts Arabic-Indic (٠-٩) and Extended Arabic-Indic (۰-۹) digits to ASCII 0-9 (FR-021).
func normalizeArabicDigits(_ input: String) -> String {
    var result = String.UnicodeScalarView()
    for scalar in input.unicodeScalars {
        switch scalar.value {
        case 0x0660...0x0669: result.append(Unicode.Scalar(0x30 + scalar.value - 0x0660)!)
        case 0x06F0...0x06F9: result.append(Unicode.Scalar(0x30 + scalar.value - 0x06F0)!)
        default: result.append(scalar)
        }
    }
    return String(result)
}

enum MbFieldKind: Sendable {
    case text
    /// Email, phone, ID, URL: forced left to right.
    case ltr
    /// Accepts Arabic-Indic digits and stores ASCII.
    case number
    /// A number plus the school's currency suffix, tabular digits.
    case amount

    var isLTR: Bool { self != .text }

    /// What a keystroke or a paste may leave in the field.
    func filter(_ raw: String) -> String {
        switch self {
        case .number, .amount: normalizeArabicDigits(raw)
        case .text, .ltr: raw
        }
    }

    fileprivate var keyboard: UIKeyboardType {
        switch self {
        case .number: .numberPad
        case .amount: .decimalPad
        case .ltr: .emailAddress
        case .text: .default
        }
    }
}

/// The border of a field: 1 point `stone`, 2 points `main` on focus, 2 points `absent` on error.
struct MbFieldSurface: ViewModifier {
    var fill: Color
    var border: Color
    var width: CGFloat
    @Environment(\.mbTheme) private var theme

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        content
            .background(fill, in: shape)
            .overlay(shape.strokeBorder(border, lineWidth: width))
            .contentShape(shape)
    }
}

extension View {
    func mbFieldSurface(fill: Color, border: Color, width: CGFloat) -> some View {
        modifier(MbFieldSurface(fill: fill, border: border, width: width))
    }
}

/// #4 Text field · حقل نصي.
struct MbTextField: View {
    let label: String
    @Binding var text: String
    var kind: MbFieldKind = .text
    var help: String?
    var error: String?
    var currencySuffix: String?
    var enabled = true
    var readOnly = false
    var required = false
    /// Centres the label over the field, for centred pages such as sign-in.
    var labelCentered = false
    /// Takes the keyboard when it appears.
    var autofocus = false
    /// For numbers that can be negative; nil follows `kind`.
    var keyboard: UIKeyboardType?

    @Environment(\.mbTheme) private var theme
    @Environment(\.isEnabled) private var environmentEnabled
    @ScaledMetric(relativeTo: .body) private var control = Tokens.Size.control
    @FocusState private var focused: Bool
    @Environment(\.mbRefused) private var refused

    private var hasError: Bool { !(error ?? "").isEmpty }
    private var isEnabled: Bool { enabled && environmentEnabled }

    var body: some View {
        let colors = theme.colors
        let border: Color = readOnly ? colors.surface : hasError ? colors.absent : focused ? colors.main : colors.stone
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            Text(verbatim: required ? "\(label) *" : label)
                .mbText(theme.type.small).fontWeight(.semibold)
                .foregroundStyle(colors.fg)
                .frame(maxWidth: .infinity, alignment: labelCentered ? .center : .leading)
                .accessibilityHidden(true)
            HStack(spacing: Tokens.Space.s2) {
                field
                    // The left edge, asked for as the trailing one: `.leading` follows the keyboard's language, and with
                    // an Arabic keyboard the digits being typed were laid out past the visible part of the field.
                    .multilineTextAlignment(kind.isLTR ? .trailing : .leading)
                    .environment(\.layoutDirection, kind.isLTR ? .rightToLeft : layoutDirection)
                if kind == .amount, let currencySuffix, !currencySuffix.isEmpty {
                    Text(verbatim: currencySuffix).mbText(theme.type.small).foregroundStyle(colors.fg2)
                        .accessibilityHidden(true)
                }
            }
            .padding(.horizontal, Tokens.Space.s3)
            .padding(.vertical, Tokens.Space.s2)
            .frame(minHeight: control)
            .mbFieldSurface(
                fill: (!isEnabled || readOnly) ? colors.surface : colors.raised,
                border: border, width: hasError || focused ? Tokens.Size.focusRing : Tokens.Size.hair
            )
            .onTapGesture { if isEnabled && !readOnly { focused = true } }
            if hasError, let error {
                MbFieldMessage(text: error, isError: true)
            } else if let help, !help.isEmpty {
                MbFieldMessage(text: help)
            }
        }
    }

    @Environment(\.layoutDirection) private var layoutDirection

    private var field: some View {
        let binding = Binding(get: { text }, set: { text = kind.filter($0) })
        return TextField("", text: binding)
            .focused($focused)
            .mbText(theme.type.body)
            .monospacedDigit()
            .foregroundStyle(isEnabled ? theme.colors.fg : theme.colors.stone)
            .tint(theme.colors.main)
            .keyboardType(keyboard ?? kind.keyboard)
            .onAppear { if autofocus { focused = true } }
            .onChange(of: refused) { _, attempt in if attempt > 0 { focused = true } }
            .textInputAutocapitalization(kind.isLTR ? .never : nil)
            .autocorrectionDisabled(kind.isLTR)
            .disabled(!isEnabled || readOnly)
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityLabel(required ? "\(label) *" : label)
            .accessibilityHint(hasError ? (error ?? "") : (help ?? ""))
    }
}

/// A refused form shows and focuses its first refused field: `attempt` counts the refusals, so that the same
/// field shows again after a second one.
struct MbRefusal: Equatable {
    var field: String?
    var attempt = 0
}

private struct MbRefusedKey: EnvironmentKey { static let defaultValue = 0 }

extension EnvironmentValues {
    /// Above zero for the field a refusal points at.
    var mbRefused: Int {
        get { self[MbRefusedKey.self] }
        set { self[MbRefusedKey.self] = newValue }
    }
}

extension View {
    /// Names a field of the form for `mbReveals`.
    func mbField(_ key: String, _ refusal: MbRefusal) -> some View {
        id(key).environment(\.mbRefused, refusal.field == key ? refusal.attempt : 0)
    }
}

/// Wraps the scroll view of a form: scrolls to the field the refusal names.
struct MbReveals<Content: View>: View {
    let refusal: MbRefusal
    @ViewBuilder let content: Content

    var body: some View {
        ScrollViewReader { proxy in
            content.onChange(of: refusal) { _, now in
                guard let field = now.field else { return }
                withAnimation { proxy.scrollTo(field, anchor: .center) }
            }
        }
    }
}

/// #5 Text area · نص متعدد الأسطر. Grows from 3 to 8 lines, then scrolls; the counter shows from 80%
/// of `maxChars`.
struct MbTextArea: View {
    let label: String
    @Binding var text: String
    var maxChars: Int?
    var help: String?
    var error: String?
    var enabled = true
    var required = false

    @Environment(\.mbTheme) private var theme
    @Environment(\.isEnabled) private var environmentEnabled
    @FocusState private var focused: Bool

    private var hasError: Bool { !(error ?? "").isEmpty }
    private var isEnabled: Bool { enabled && environmentEnabled }

    /// The counter appears once the text reaches 80% of the limit.
    nonisolated static func showsCounter(count: Int, maxChars: Int?) -> Bool {
        guard let maxChars else { return false }
        return count * 10 >= maxChars * 8
    }

    var body: some View {
        let colors = theme.colors
        let count = text.count
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            Text(verbatim: required ? "\(label) *" : label)
                .mbText(theme.type.small).fontWeight(.semibold)
                .foregroundStyle(colors.fg)
                .accessibilityHidden(true)
            TextField("", text: limited, axis: .vertical)
                .lineLimit(3...8)
                .focused($focused)
                .mbText(theme.type.body)
                .foregroundStyle(isEnabled ? colors.fg : colors.stone)
                .tint(colors.main)
                .disabled(!isEnabled)
                .multilineTextAlignment(.leading)
                .frame(maxWidth: .infinity, minHeight: 72, alignment: .topLeading)
                .padding(Tokens.Space.s3)
                .mbFieldSurface(
                    fill: isEnabled ? colors.raised : colors.surface,
                    border: hasError ? colors.absent : focused ? colors.main : colors.stone,
                    width: hasError || focused ? Tokens.Size.focusRing : Tokens.Size.hair
                )
                .onTapGesture { if isEnabled { focused = true } }
                .accessibilityLabel(required ? "\(label) *" : label)
                .accessibilityHint(hasError ? (error ?? "") : (help ?? ""))
            if let maxChars, Self.showsCounter(count: count, maxChars: maxChars) {
                // A left-to-right isolate reads "168 / 180" in Arabic too (FR-037).
                Text(verbatim: "\u{2066}\(count) / \(maxChars)\u{2069}")
                    .mbText(theme.type.caption).monospacedDigit()
                    .foregroundStyle(count >= maxChars ? colors.absent : colors.fg2)
            }
            if hasError, let error {
                MbFieldMessage(text: error, isError: true)
            } else if let help, !help.isEmpty {
                MbFieldMessage(text: help)
            }
        }
    }

    private var limited: Binding<String> {
        Binding(
            get: { text },
            set: { next in
                if let maxChars, next.count > maxChars { return }
                text = next
            }
        )
    }
}

/// #6 One-time code input · رمز الدخول. One logical field drawn as six left-to-right boxes
/// (42 by 50), converting Arabic-Indic digits to ASCII, with `.oneTimeCode` autofill. `onComplete`
/// runs when the sixth digit arrives (the code submits automatically).
struct MbCodeInput: View {
    nonisolated static let length = 6

    @Binding var code: String
    /// The accessible name; the sign-in code label when nil.
    var label: String?
    var error: String?
    var locked = false
    /// Takes the keyboard as it appears.
    var autofocus = false
    var resendLabel: String?
    var onResend: (() -> Void)?
    var onComplete: (() -> Void)?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @ScaledMetric(relativeTo: .title) private var boxHeight = 50
    @FocusState private var focused: Bool

    init(
        code: Binding<String>, label: String? = nil, error: String? = nil, locked: Bool = false, autofocus: Bool = false,
        resendLabel: String? = nil, onResend: (() -> Void)? = nil, onComplete: (() -> Void)? = nil
    ) {
        _code = code
        self.label = label
        self.error = error
        self.locked = locked
        self.autofocus = autofocus
        self.resendLabel = resendLabel
        self.onResend = onResend
        self.onComplete = onComplete
    }

    /// Arabic-Indic digits become ASCII, anything but digits is dropped, six at most (paste fills all six).
    nonisolated static func sanitize(_ raw: String) -> String {
        String(normalizeArabicDigits(raw).filter { $0.isASCII && $0.isNumber }.prefix(length))
    }

    private var hasError: Bool { !(error ?? "").isEmpty }

    var body: some View {
        let colors = theme.colors
        let name = label ?? l10n.t("sign-in-code-label")
        let digits = Array(Self.sanitize(code))
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            // Centred over the six boxes, which sit centred on every page that uses them.
            Text(verbatim: name).mbText(theme.type.caption).foregroundStyle(colors.fg)
                .frame(maxWidth: .infinity)
                .accessibilityHidden(true)
            ZStack {
                HStack(spacing: Tokens.Space.s2) {
                    ForEach(0..<Self.length, id: \.self) { index in
                        box(index: index, digits: digits)
                    }
                }
                .accessibilityHidden(true)
                // One invisible input over the boxes keeps natural typing, paste and autofill.
                TextField("", text: Binding(get: { String(digits) }, set: { code = Self.sanitize($0) }))
                    .focused($focused)
                    .keyboardType(.numberPad)
                    .textContentType(.oneTimeCode)
                    .foregroundStyle(.clear)
                    .tint(.clear)
                    .disabled(locked)
                    // Clear text and caret hide it; an opacity below 1 stops it taking focus on iOS 26.
                    .accessibilityLabel(name)
                    .accessibilityValue(String(digits))
                    .accessibilityHint(hasError ? (error ?? "") : "")
            }
            .environment(\.layoutDirection, .leftToRight)
            .frame(maxWidth: .infinity, alignment: .leading)
            if hasError, let error { MbFieldMessage(text: error, isError: true) }
            if let resendLabel, !resendLabel.isEmpty, let onResend {
                MbLink(resendLabel, enabled: !locked, action: onResend)
            }
        }
        .onAppear { if autofocus { focused = true } }
        .onChange(of: code) { old, new in
            if Self.sanitize(old).count < Self.length, Self.sanitize(new).count == Self.length { onComplete?() }
        }
    }

    private func box(index: Int, digits: [Character]) -> some View {
        let colors = theme.colors
        let current = focused && !locked && index == min(digits.count, Self.length - 1)
        let border: Color = locked ? colors.line : hasError ? colors.absent : current ? colors.main : colors.stone
        return Text(verbatim: index < digits.count ? String(digits[index]) : "")
            .mbText(theme.type.title).monospacedDigit()
            .minimumScaleFactor(0.5)
            .foregroundStyle(locked ? colors.stone : colors.fg)
            .frame(width: 42, height: boxHeight)
            .mbFieldSurface(
                fill: locked ? colors.surface : colors.raised, border: border,
                width: current || hasError ? Tokens.Size.focusRing : Tokens.Size.hair
            )
    }
}

/// #7 Search field · بحث. A search icon at the start, a clear button at the end when not empty, a busy
/// arc in place of the icon while loading.
struct MbSearchField: View {
    let label: String
    @Binding var query: String
    var loading = false
    /// The clear button's name; "clear filter" when nil.
    var clearLabel: String?
    /// Off to show the label inside the empty field only (028 M01).
    var showsLabel = true
    /// Takes the keyboard when it appears (044 FR-002).
    var autofocus = false
    var onFocus: ((Bool) -> Void)?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @ScaledMetric(relativeTo: .body) private var control = Tokens.Size.control
    @FocusState private var focused: Bool

    var body: some View {
        let colors = theme.colors
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            if showsLabel {
                Text(verbatim: label).mbText(theme.type.caption).foregroundStyle(colors.fg)
                    .accessibilityHidden(true)
            }
            HStack(spacing: Tokens.Space.s2) {
                if loading {
                    MbSpinner(size: Tokens.Size.iconMd, color: colors.main)
                } else {
                    MbIconImage(name: "search", color: colors.fg2)
                }
                TextField("", text: $query)
                    .focused($focused)
                    .submitLabel(.search)
                    .mbText(theme.type.body)
                    .foregroundStyle(colors.fg)
                    .tint(colors.main)
                    .multilineTextAlignment(.leading)
                    .accessibilityLabel(label)
                    .mbPlaceholder(label, shown: !showsLabel && query.isEmpty, style: theme.type.body)
                if !query.isEmpty {
                    MbIconButton(icon: "x", label: clearLabel ?? l10n.t("audit-filter-clear")) { query = "" }
                }
            }
            .padding(.leading, Tokens.Space.s3)
            .padding(.trailing, Tokens.Space.s1)
            .frame(minHeight: control)
            .mbFieldSurface(
                fill: colors.raised, border: focused ? colors.main : colors.stone,
                width: focused ? Tokens.Size.focusRing : Tokens.Size.hair
            )
            .onTapGesture { focused = true }
        }
        .onAppear { if autofocus { focused = true } }
        .onChange(of: focused) { onFocus?(focused) }
    }
}

/// #8 Select · قائمة اختيار. Its options open under the field, as the date picker's month does, with a search field
/// above 10. The system menu would follow the phone's language instead of the app's.
struct MbSelect: View {
    let label: String
    let options: [MbOption]
    var selectedId: String?
    /// Shown while nothing is chosen; "choose" when nil.
    var placeholder: String?
    var error: String?
    var enabled = true
    let onSelect: (String) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.isEnabled) private var environmentEnabled
    @ScaledMetric(relativeTo: .body) private var control = Tokens.Size.control
    @State private var open = false
    @State private var search = ""

    /// Above this many options the list shows a search field.
    nonisolated static let searchThreshold = 10
    /// Above this many the list scrolls in its own box, cut mid-row so that it shows there is more.
    nonisolated static let scrollThreshold = 6
    @ScaledMetric(relativeTo: .body) private var listHeight: CGFloat = 256

    /// Options matching `search` in their label or detail, ignoring case and diacritics.
    nonisolated static func filter(_ options: [MbOption], search: String) -> [MbOption] {
        return options.filter { ArabicSearch.matches($0.label, search) || ArabicSearch.matches($0.detail ?? "", search) }
    }

    private var hasError: Bool { !(error ?? "").isEmpty }
    private var isEnabled: Bool { enabled && environmentEnabled }

    var body: some View {
        let colors = theme.colors
        let selected = options.first { $0.id == selectedId }
        let shown = selected?.label ?? placeholder ?? l10n.t("action-choose")
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            Text(verbatim: label).mbText(theme.type.caption).foregroundStyle(colors.fg)
                .accessibilityHidden(true)
            Button { withAnimation(reduceMotion ? nil : .snappy(duration: 0.2)) { open.toggle() } } label: {
                HStack {
                    Text(verbatim: shown)
                        .mbText(theme.type.body)
                        .foregroundStyle(!isEnabled ? colors.stone : selected == nil ? colors.fg2 : colors.fg)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    MbIconImage(name: "chevron-down", color: isEnabled ? colors.fg2 : colors.stone)
                        .rotationEffect(.degrees(open ? 180 : 0))
                }
                .padding(.horizontal, Tokens.Space.s3)
                .padding(.vertical, Tokens.Space.s2)
                .frame(minHeight: control)
                .mbFieldSurface(
                    fill: isEnabled ? colors.raised : colors.surface,
                    border: hasError ? colors.absent : open ? colors.main : colors.stone,
                    width: hasError || open ? Tokens.Size.focusRing : Tokens.Size.hair
                )
            }
            .buttonStyle(.plain)
            .disabled(!isEnabled)
            .accessibilityLabel(label)
            .accessibilityValue(shown)
            .accessibilityHint(hasError ? (error ?? "") : "")
            if open && isEnabled { list }
            if hasError, let error { MbFieldMessage(text: error, isError: true) }
        }
        .onChange(of: open) { _, _ in search = "" }
    }

    private var list: some View {
        let found = Self.filter(options, search: search)
        return MbListCard {
            if options.count > Self.searchThreshold {
                MbSearchField(label: l10n.t("action-search"), query: $search, showsLabel: false).padding(Tokens.Space.s2)
                MbHairline()
            }
            if options.count > Self.scrollThreshold {
                ScrollView { LazyVStack(spacing: 0) { rows(found) } }
                    .frame(height: listHeight)
                    .mbNoPull()
            } else {
                rows(found)
            }
        }
    }

    private func rows(_ found: [MbOption]) -> some View {
        ForEach(found) { option in
            let selected = option.id == selectedId
            MbListRow(
                primary: option.label, secondary: option.detail, selected: selected, enabled: option.enabled,
                showDivider: option.id != found.last?.id,
                onTap: {
                    onSelect(option.id)
                    withAnimation(reduceMotion ? nil : .snappy(duration: 0.2)) { open = false }
                },
                leading: { EmptyView() },
                trailing: {
                    if selected { MbIconImage(name: "check", color: theme.colors.mainText) }
                }
            )
            .accessibilityValue(selected ? l10n.t("android-selected") : "")
        }
    }
}

#Preview("Inputs · RTL · Waha") {
    @Previewable @State var name = "أمين"
    @Previewable @State var email = "amine@example.test"
    @Previewable @State var notice = "نص الإعلان"
    @Previewable @State var code = "123"
    @Previewable @State var query = "ريا"
    @Previewable @State var city: String? = nil
    return ScrollView {
        VStack(spacing: 16) {
            MbTextField(label: "الاسم", text: $name, help: "كما في الوثيقة", required: true)
            MbTextField(label: "البريد", text: $email, kind: .ltr, error: "عنوان غير صالح")
            MbTextArea(label: "الإعلان", text: $notice, maxChars: 12)
            MbCodeInput(code: $code, error: "الرمز غير صحيح", resendLabel: "إعادة الإرسال") {}
            MbSearchField(label: "بحث", query: $query)
            MbSelect(label: "المدينة", options: [MbOption(id: "a", label: "تونس"), MbOption(id: "b", label: "صفاقس")], selectedId: city) { city = $0 }
        }
        .padding()
    }
    .mbTheme(paletteId: nil, styleId: "waha", appearance: .light)
    .environment(\.layoutDirection, .rightToLeft)
}

#Preview("Inputs · RTL · Daftar dark") {
    @Previewable @State var name = ""
    return MbTextField(label: "الاسم", text: $name)
        .padding()
        .background(Color.black)
        .mbTheme(paletteId: nil, styleId: "daftar", appearance: .dark)
        .environment(\.layoutDirection, .rightToLeft)
}

extension View {
    /// A single-line field's placeholder, drawn by SwiftUI at the start of the line. UIKit's `prompt:` sat at
    /// the left edge in Arabic (the app forces the direction, the field's UIKit view does not follow it).
    /// Multi-line fields (`axis: .vertical`) place their prompt correctly and keep `prompt:`.
    func mbPlaceholder(_ text: String, shown: Bool, style: MbTextStyle) -> some View {
        modifier(MbPlaceholder(text: text, shown: shown, style: style))
    }
}

private struct MbPlaceholder: ViewModifier {
    let text: String
    let shown: Bool
    let style: MbTextStyle
    @Environment(\.mbTheme) private var theme

    func body(content: Content) -> some View {
        ZStack(alignment: .leading) {
            if shown {
                Text(verbatim: text).mbText(style).foregroundStyle(theme.colors.fg2)
                    .lineLimit(1)
                    .accessibilityHidden(true)
                    .allowsHitTesting(false)
            }
            // the prompt used to name the field for VoiceOver; keep that name
            content.accessibilityLabel(text)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
