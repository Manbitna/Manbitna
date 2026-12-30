import SwiftUI

/// A value the page keeps while its sheet is up, so the sheet does not empty while it slides away.
private struct StudentSheetModifier<Value: Sendable, Sheet: View>: ViewModifier {
    @Binding var value: Value?
    let title: (Value) -> String
    let sheet: (Value) -> Sheet

    @State private var shown: Value?

    func body(content: Content) -> some View {
        content
            .onChange(of: value != nil, initial: true) { _, present in
                if present { shown = value }
            }
            .mbBottomSheetForm(
                isPresented: Binding(get: { value != nil }, set: { if !$0 { value = nil } }), title: shown.map(title)
            ) {
                if let shown { sheet(shown) }
            }
    }
}

extension View {
    /// A bottom sheet (#36) for the optional `value` the page sets: shown while it is non-nil.
    func studentSheet<Value: Sendable, Sheet: View>(
        _ value: Binding<Value?>, title: @escaping (Value) -> String, @ViewBuilder content: @escaping (Value) -> Sheet
    ) -> some View {
        modifier(StudentSheetModifier(value: value, title: title, sheet: content))
    }
}

/// The inside of a student sheet: the body of a form, padded as the Android sheets are, and its buttons, which
/// stay above the keyboard while the body scrolls under them.
struct StudentSheetBody<Content: View, Footer: View>: View {
    var refusal = MbRefusal()
    @ViewBuilder var content: Content
    @ViewBuilder var footer: Footer

    @Environment(\.mbSheetSurface) private var surface

    var body: some View {
        MbReveals(refusal: refusal) {
            MbBottomSheetSurface(title: surface.title, hasFooter: Footer.self != EmptyView.self, onHeight: surface.onHeight) {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) { content }
                    .padding(Tokens.Space.s4)
                    .frame(maxWidth: .infinity, alignment: .leading)
            } footer: {
                footer
            }
        }
    }
}

extension StudentSheetBody where Footer == EmptyView {
    init(@ViewBuilder content: () -> Content) {
        self.init(content: content, footer: { EmptyView() })
    }
}

/// A section title inside a padded form: the caption of a section header (#23) without its own margins.
struct StudentSectionTitle: View {
    let text: String
    @Environment(\.mbTheme) private var theme

    var body: some View {
        Text(verbatim: text)
            .mbText(theme.type.caption)
            .foregroundStyle(theme.colors.fg2)
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityAddTraits(.isHeader)
    }
}

/// A client-side check names its field error by code (`validation_required`); the school's own field
/// errors are already sentences.
func studentFieldError(_ raw: String?, _ l10n: L10n) -> String? {
    switch raw {
    case "validation_required": l10n.t("validation-required")
    case "validation_reason_required": l10n.t("validation-reason-required")
    case "validation_name_required": l10n.t("validation-name-required")
    case let other: other
    }
}

/// An Arabic-Indic or Persian digit in a typed date, number or phone becomes ASCII before it is sent.
func studentAscii(_ text: String) -> String {
    normalizeArabicDigits(text).trimmingCharacters(in: .whitespacesAndNewlines)
}

/// What a record screen shows before its record arrives: a skeleton, the failure, or the record.
struct StudentLoadedView<Value: Sendable, Content: View>: View {
    let failure: StudentFailure?
    let value: Value?
    @ViewBuilder var content: (Value) -> Content

    @Environment(\.l10n) private var l10n

    var body: some View {
        if let value {
            content(value)
        } else if let failure {
            MbBanner(kind: .error, text: failure.message(l10n)).padding(Tokens.Space.s4)
        } else {
            MbSkeleton().padding(Tokens.Space.s4)
        }
    }
}
