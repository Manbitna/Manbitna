import ImageIO
import PhotosUI
import SwiftUI
import UIKit

@MainActor @Observable
final class ProfilePhotoDraft {
    var jpeg: String?
    var loading = false
}

struct MbProfilePortrait: View {
    let name: String
    let photo: String?

    var body: some View {
        if let photo, let bytes = Data(base64Encoded: photo), let portrait = UIImage(data: bytes) {
            Image(uiImage: portrait)
                .resizable().scaledToFill()
                .frame(width: 56, height: 56)
                .clipShape(Circle())
                .accessibilityHidden(true)
        } else {
            MbAvatar(name: name, size: 56)
        }
    }
}

/// The portrait is the control: tap to pick a photo, or to change or remove the one there is (024 FR-010).
struct MbProfilePhotoPicker: View {
    let draft: ProfilePhotoDraft
    var name = ""
    var photo: String?
    var saving = false
    var onRemove: (() -> Void)?
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @State private var selection: PhotosPickerItem?
    @State private var picking = false
    @State private var invalid = false

    private var shown: String? { draft.jpeg ?? photo }
    private var removable: Bool { draft.jpeg != nil || (photo != nil && onRemove != nil) }
    private var label: String { l10n.t(shown == nil ? "profile-photo-optional" : "profile-photo-change") }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            Group {
                if removable {
                    Menu {
                        Button(l10n.t("profile-photo-change")) { picking = true }
                        Button(l10n.t("profile-photo-remove"), role: .destructive) {
                            invalid = false
                            if draft.jpeg != nil { draft.jpeg = nil } else { onRemove?() }
                        }
                    } label: {
                        face
                    }
                } else {
                    Button { picking = true } label: { face }
                }
            }
            .buttonStyle(.plain)
            .disabled(draft.loading || saving)
            .accessibilityLabel(label)
            .accessibilityIdentifier("profile.photo")
            if invalid { MbBanner(kind: .error, text: l10n.t("profile-photo-invalid")) }
        }
        .photosPicker(isPresented: $picking, selection: $selection, matching: .images)
        .task(id: selection) {
            guard let selection else { return }
            draft.loading = true
            invalid = false
            defer {
                draft.loading = false
                self.selection = nil
            }
            guard let data = try? await selection.loadTransferable(type: Data.self) else {
                if !Task.isCancelled { invalid = true }
                return
            }
            guard !Task.isCancelled else { return }
            let jpeg = await Task.detached { Self.encode(data) }.value
            guard !Task.isCancelled else { return }
            if let jpeg {
                draft.jpeg = jpeg
            } else {
                invalid = true
            }
        }
    }

    private var face: some View {
        let empty = name.isEmpty && shown == nil
        return HStack(spacing: Tokens.Space.s3) {
            ZStack(alignment: empty ? .center : .bottomTrailing) {
                if empty {
                    Circle().fill(theme.colors.surface)
                        .overlay(Circle().stroke(theme.colors.line, lineWidth: 1))
                        .frame(width: 56, height: 56)
                } else {
                    MbProfilePortrait(name: name, photo: shown)
                }
                // The ring keeps the badge apart from the green of a record's band.
                Circle().fill(theme.colors.main).stroke(theme.colors.raised, lineWidth: 1.5).frame(width: 24, height: 24)
                    .overlay {
                        if draft.loading || saving {
                            ProgressView().controlSize(.mini).tint(theme.colors.onMain)
                        } else {
                            MbIconImage(name: "camera", size: 14, color: theme.colors.onMain)
                        }
                    }
            }
            if name.isEmpty {
                Text(verbatim: label).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.mainText)
            }
        }
        .contentShape(Rectangle())
    }

    private nonisolated static func encode(_ data: Data) -> String? {
        guard data.count <= 20 * 1024 * 1024,
              let source = CGImageSourceCreateWithData(data as CFData, nil),
              let image = CGImageSourceCreateThumbnailAtIndex(source, 0, [
                kCGImageSourceCreateThumbnailFromImageAlways: true,
                kCGImageSourceCreateThumbnailWithTransform: true,
                kCGImageSourceThumbnailMaxPixelSize: 384,
              ] as CFDictionary),
              let jpeg = UIImage(cgImage: image).jpegData(compressionQuality: 0.82),
              jpeg.count <= 96 * 1024 else { return nil }
        return jpeg.base64EncodedString()
    }
}

struct MbProfilePhotoEditor: View {
    let name: String
    let photo: String?
    let save: (String?) async -> Bool
    @State private var draft = ProfilePhotoDraft()
    @State private var saving = false
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbProfilePhotoPicker(draft: draft, name: name, photo: photo, saving: saving) { update(nil) }
            if let jpeg = draft.jpeg {
                MbButton(l10n.t("profile-photo-save"), loading: saving, enabled: !draft.loading) { update(jpeg) }
            }
        }
    }

    private func update(_ photo: String?) {
        saving = true
        Task {
            if await save(photo) { draft.jpeg = nil }
            saving = false
        }
    }
}
