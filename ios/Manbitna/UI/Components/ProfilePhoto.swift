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

struct MbProfilePhotoPicker: View {
    let draft: ProfilePhotoDraft
    @Environment(\.l10n) private var l10n
    @State private var selection: PhotosPickerItem?
    @State private var invalid = false

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            PhotosPicker(selection: $selection, matching: .images) {
                Text(verbatim: l10n.t("profile-photo-optional"))
            }
            .disabled(draft.loading)
            if let jpeg = draft.jpeg {
                MbProfilePortrait(name: "", photo: jpeg)
                MbButton(l10n.t("profile-photo-remove"), variant: .quiet, enabled: !draft.loading) {
                    draft.jpeg = nil
                    invalid = false
                }
            }
            if draft.loading { ProgressView() }
            if invalid { MbBanner(kind: .error, text: l10n.t("profile-photo-invalid")) }
        }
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
    let hasPhoto: Bool
    let save: (String?) async -> Bool
    @State private var draft = ProfilePhotoDraft()
    @State private var saving = false
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbProfilePhotoPicker(draft: draft).disabled(saving)
            if let jpeg = draft.jpeg {
                MbButton(l10n.t("profile-photo-save"), loading: saving, enabled: !draft.loading) { update(jpeg) }
            } else if hasPhoto {
                MbButton(l10n.t("profile-photo-remove"), variant: .quiet, loading: saving, enabled: !draft.loading) { update(nil) }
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
