import SwiftUI

// Port of Android `ui/components/Inputs.kt` `MbFilePicker` (009 component 41).

struct MbPickedFile: Equatable, Sendable {
    var name: String
    /// The size as shown ("120 KB"), in the school's digits.
    var sizeLabel: String
}

/// #41 File picker · اختيار ملف. A label, a secondary button, the chosen file's name (a left-to-right
/// isolate) with its size, and help or an error (#40). The caller wires `onPick` to
/// `.fileImporter(…)` (documents) or `PhotosPicker` (images) and checks the type and size before
/// upload; the server checks again.
struct MbFilePicker: View {
    let label: String
    var pickedFile: MbPickedFile?
    var buttonLabel: String?
    var help: String?
    var error: String?
    var enabled = true
    let onPick: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    init(
        label: String, pickedFile: MbPickedFile? = nil, buttonLabel: String? = nil, help: String? = nil,
        error: String? = nil, enabled: Bool = true, onPick: @escaping () -> Void
    ) {
        self.label = label
        self.pickedFile = pickedFile
        self.buttonLabel = buttonLabel
        self.help = help
        self.error = error
        self.enabled = enabled
        self.onPick = onPick
    }

    var body: some View {
        let colors = theme.colors
        let button = buttonLabel ?? l10n.t("import-file-choose")
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            Text(verbatim: label)
                .mbText(theme.type.caption)
                .foregroundStyle(colors.fg)
                .accessibilityHidden(true)
            HStack(spacing: Tokens.Space.s3) {
                MbButton(button, variant: .secondary, icon: "upload", enabled: enabled, action: onPick)
                    .accessibilityLabel("\(label), \(button)")
                    .accessibilityValue(pickedFile?.name ?? "")
                if let pickedFile {
                    VStack(alignment: .leading, spacing: 0) {
                        Text(verbatim: mbLTRIsolate(pickedFile.name))
                            .mbText(theme.type.bodyStrong)
                            .foregroundStyle(colors.fg)
                        Text(verbatim: pickedFile.sizeLabel)
                            .mbText(theme.type.caption)
                            .monospacedDigit()
                            .foregroundStyle(colors.fg2)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .accessibilityElement(children: .combine)
                }
            }
            if let error, !error.isEmpty {
                MbFieldMessage(text: error, isError: true)
            } else if let help, !help.isEmpty {
                MbFieldMessage(text: help)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
