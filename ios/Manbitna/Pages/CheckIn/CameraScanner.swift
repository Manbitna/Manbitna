import AVFoundation
import SwiftUI

/// The camera reading student-card QR codes, one code after another (028 FR-010, M05): the rear camera by
/// default, a switch when the phone has two, capture only while `active` (the screen is in front and the
/// app is in the foreground), no footage kept. The same card in front of the lens is reported once per
/// `CheckInModel.repeatWindow`, by the model.
struct CameraScanner: UIViewControllerRepresentable {
    var active: Bool
    var front: Bool
    let onCode: (String) -> Void
    let onProblem: (CameraProblem) -> Void
    /// Whether this phone has a camera on each side.
    let onSwitchable: (Bool) -> Void

    func makeUIViewController(context: Context) -> ScannerController {
        ScannerController(onCode: onCode, onProblem: onProblem, onSwitchable: onSwitchable)
    }

    func updateUIViewController(_ controller: ScannerController, context: Context) {
        controller.set(active: active, front: front)
    }
}

final class ScannerController: UIViewController, @preconcurrency AVCaptureMetadataOutputObjectsDelegate {
    private let onCode: (String) -> Void
    private let onProblem: (CameraProblem) -> Void
    private let onSwitchable: (Bool) -> Void
    private nonisolated(unsafe) let session = AVCaptureSession()
    private var preview: AVCaptureVideoPreviewLayer?
    private var configured = false
    private var wantsActive = false
    private var wantsFront = false
    private var shownFront = false

    init(onCode: @escaping (String) -> Void, onProblem: @escaping (CameraProblem) -> Void, onSwitchable: @escaping (Bool) -> Void) {
        self.onCode = onCode
        self.onProblem = onProblem
        self.onSwitchable = onSwitchable
        super.init(nibName: nil, bundle: nil)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override func viewDidLoad() {
        super.viewDidLoad()
        Task { await prepare() }
    }

    /// Asks for the camera on entry (FR-010); a refusal or a missing camera is told, never silent.
    private func prepare() async {
        let granted = await AVCaptureDevice.requestAccess(for: .video)
        guard granted else { return onProblem(.denied) }
        guard Self.camera(front: false) != nil || Self.camera(front: true) != nil else { return onProblem(.missing) }
        onSwitchable(Self.camera(front: false) != nil && Self.camera(front: true) != nil)
        guard configure(front: wantsFront) else { return onProblem(.failed) }
        configured = true
        apply()
    }

    private static func camera(front: Bool) -> AVCaptureDevice? {
        AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: front ? .front : .back)
    }

    private func configure(front: Bool) -> Bool {
        // Rear by default; the other side when the phone has only that one.
        guard let device = Self.camera(front: front) ?? Self.camera(front: !front),
              let input = try? AVCaptureDeviceInput(device: device)
        else { return false }
        session.beginConfiguration()
        defer { session.commitConfiguration() }
        session.inputs.forEach { session.removeInput($0) }
        guard session.canAddInput(input) else { return false }
        session.addInput(input)
        shownFront = device.position == .front
        if session.outputs.isEmpty {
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
        }
        return true
    }

    func set(active: Bool, front: Bool) {
        wantsActive = active
        wantsFront = front
        if configured { apply() }
    }

    private func apply() {
        if wantsFront != shownFront { _ = configure(front: wantsFront) }
        let wanted = wantsActive
        // Starting and stopping block until the camera answers.
        DispatchQueue.global(qos: .userInitiated).async { [session] in
            if wanted, !session.isRunning {
                session.startRunning()
            } else if !wanted, session.isRunning {
                session.stopRunning()
            }
        }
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
        guard wantsActive, let text = (objects.first as? AVMetadataMachineReadableCodeObject)?.stringValue else { return }
        onCode(text)
    }
}
