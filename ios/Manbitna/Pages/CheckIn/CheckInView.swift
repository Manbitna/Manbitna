import AVFoundation
import SwiftUI

/// The student's check-in (020 FR-005, FR-009; Android `CheckInScreen`): scan, then one sentence saying
/// what happened.
struct CheckInView: View {
    let model: CheckInModel
    let onBack: () -> Void

    @State private var scanning = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                status
                if scanning {
                    QRScanner(
                        onCode: { code in
                            scanning = false
                            Task { await model.scanned(code) }
                        },
                        onUnavailable: {
                            scanning = false
                            model.unavailable()
                        }
                    )
                    .aspectRatio(1, contentMode: .fit)
                    .clipShape(RoundedRectangle(cornerRadius: 12))
                    .accessibilityLabel(Text(verbatim: l10n.t("check-in-scan")))
                } else if model.state != .sending {
                    MbButton(l10n.t(model.state == .ready ? "check-in-scan" : "check-in-again"), size: .wide) { scan() }
                        .accessibilityIdentifier("check-in-scan")
                }
                Spacer(minLength: 0)
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        .navigationTitle(l10n.t("check-in-scan"))
        .navigationBarTitleDisplayMode(.inline)
        // The standard bar's back (the cover is not a pushed page, so it closes the cover).
        .toolbar {
            ToolbarItem(placement: .topBarLeading) {
                Button(action: onBack) { Label(l10n.t("action-back"), systemImage: "chevron.backward") }
                    .accessibilityIdentifier("check-in-back")
            }
        }
        .task { await model.open() }
    }

    private func scan() {
        #if DEBUG
        // UI tests have no camera: they hand over the text a scan would read.
        if let text = ProcessInfo.processInfo.environment["MANBITNA_SCAN_TEXT"] {
            Task { await model.scanned(text) }
            return
        }
        #endif
        scanning = true
    }

    @ViewBuilder private var status: some View {
        switch model.state {
        case .ready:
            // 017 FR-041: say what the screen does and when it will not.
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                Text(verbatim: l10n.t("check-in-explain")).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
                Text(verbatim: l10n.t("check-in-when")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            }
            .fixedSize(horizontal: false, vertical: true)
        case .sending:
            Text(verbatim: l10n.t("check-in-sending")).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
            MbSkeleton(rows: 1)
        case .queued:
            MbBanner(kind: .info, text: l10n.t("check-in-queued"))
        case .unavailable:
            MbBanner(kind: .warning, text: l10n.t("check-in-unavailable"))
        case .failed(let error):
            MbBanner(kind: .error, text: error.userMessage(l10n))
        case .answered(let result):
            if let group = result.groupLabel {
                Text(verbatim: group).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
            }
            let accepted = result.outcome == "accepted" || result.outcome == "already_recorded"
            MbBanner(kind: accepted ? .info : .warning, text: l10n.t(CheckInModel.outcomeKey(result.outcome)))
        }
    }
}

/// The camera, reading one QR code.
private struct QRScanner: UIViewControllerRepresentable {
    let onCode: (String) -> Void
    let onUnavailable: () -> Void

    func makeUIViewController(context: Context) -> ScannerController {
        ScannerController(onCode: onCode, onUnavailable: onUnavailable)
    }

    func updateUIViewController(_ controller: ScannerController, context: Context) {}
}

private final class ScannerController: UIViewController, @preconcurrency AVCaptureMetadataOutputObjectsDelegate {
    private let onCode: (String) -> Void
    private let onUnavailable: () -> Void
    private nonisolated(unsafe) let session = AVCaptureSession()
    private var preview: AVCaptureVideoPreviewLayer?
    private var done = false

    init(onCode: @escaping (String) -> Void, onUnavailable: @escaping () -> Void) {
        self.onCode = onCode
        self.onUnavailable = onUnavailable
        super.init(nibName: nil, bundle: nil)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override func viewDidLoad() {
        super.viewDidLoad()
        Task {
            guard await AVCaptureDevice.requestAccess(for: .video), start() else { return onUnavailable() }
        }
    }

    private func start() -> Bool {
        guard let camera = AVCaptureDevice.default(for: .video),
              let input = try? AVCaptureDeviceInput(device: camera), session.canAddInput(input)
        else { return false }
        session.addInput(input)
        let output = AVCaptureMetadataOutput()
        guard session.canAddOutput(output) else { return false }
        session.addOutput(output)
        output.setMetadataObjectsDelegate(self, queue: .main)
        output.metadataObjectTypes = [.qr]
        let layer = AVCaptureVideoPreviewLayer(session: session)
        layer.videoGravity = .resizeAspectFill
        layer.frame = view.bounds
        view.layer.addSublayer(layer)
        preview = layer
        // Starting blocks until the camera runs.
        DispatchQueue.global(qos: .userInitiated).async { [session] in session.startRunning() }
        return true
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        preview?.frame = view.bounds
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        DispatchQueue.global(qos: .userInitiated).async { [session] in session.stopRunning() }
    }

    func metadataOutput(_ output: AVCaptureMetadataOutput, didOutput objects: [AVMetadataObject], from connection: AVCaptureConnection) {
        guard !done, let text = (objects.first as? AVMetadataMachineReadableCodeObject)?.stringValue else { return }
        done = true
        onCode(text)
    }
}
