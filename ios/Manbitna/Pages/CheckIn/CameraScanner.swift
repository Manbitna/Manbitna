import AVFoundation
import CoreVideo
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
    /// 060: optional Y-plane callback invoked ONLY for `/p/` sheet links; `mbc1:` cards short-circuit (SC-009).
    var onSheetFrame: ((String, [Point2D], LumaFrame) -> Void)? = nil

    func makeUIViewController(context: Context) -> ScannerController {
        ScannerController(onCode: onCode, onProblem: onProblem, onSwitchable: onSwitchable, onSheetFrame: onSheetFrame)
    }

    func updateUIViewController(_ controller: ScannerController, context: Context) {
        controller.set(active: active, front: front, onSheetFrame: onSheetFrame)
    }
}

final class ScannerController: UIViewController, @preconcurrency AVCaptureMetadataOutputObjectsDelegate, AVCaptureVideoDataOutputSampleBufferDelegate {
    private let onCode: (String) -> Void
    private let onProblem: (CameraProblem) -> Void
    private let onSwitchable: (Bool) -> Void
    private var onSheetFrame: ((String, [Point2D], LumaFrame) -> Void)?
    private nonisolated(unsafe) let session = AVCaptureSession()
    private let videoQueue = DispatchQueue(label: "manbitna.scanner.luma", qos: .userInitiated)
    private nonisolated(unsafe) var latestSheetCode: String?
    private nonisolated(unsafe) var latestQrCorners: [Point2D] = []
    private nonisolated(unsafe) var lastQrAt: TimeInterval = 0
    private var preview: AVCaptureVideoPreviewLayer?
    private var configured = false
    private var wantsActive = false
    private var wantsFront = false
    private var shownFront = false

    init(
        onCode: @escaping (String) -> Void,
        onProblem: @escaping (CameraProblem) -> Void,
        onSwitchable: @escaping (Bool) -> Void,
        onSheetFrame: ((String, [Point2D], LumaFrame) -> Void)? = nil
    ) {
        self.onCode = onCode
        self.onProblem = onProblem
        self.onSwitchable = onSwitchable
        self.onSheetFrame = onSheetFrame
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
            if onSheetFrame != nil {
                let video = AVCaptureVideoDataOutput()
                video.videoSettings = [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_420YpCbCr8BiPlanarFullRange]
                video.alwaysDiscardsLateVideoFrames = true
                if session.canAddOutput(video) {
                    session.addOutput(video)
                    video.setSampleBufferDelegate(self, queue: videoQueue)
                }
            }
            let layer = AVCaptureVideoPreviewLayer(session: session)
            layer.videoGravity = .resizeAspectFill
            layer.frame = view.bounds
            view.layer.addSublayer(layer)
            preview = layer
        }
        return true
    }

    func set(active: Bool, front: Bool, onSheetFrame: ((String, [Point2D], LumaFrame) -> Void)? = nil) {
        wantsActive = active
        wantsFront = front
        self.onSheetFrame = onSheetFrame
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
        guard wantsActive, let obj = objects.first as? AVMetadataMachineReadableCodeObject, let text = obj.stringValue else { return }
        if onSheetFrame != nil && !text.hasPrefix("mbc1:") && text.contains("/p/") {
            let corners = obj.corners.map { Point2D(x: Double($0.x), y: Double($0.y)) }
            latestSheetCode = text
            latestQrCorners = corners
            lastQrAt = ProcessInfo.processInfo.systemUptime
        } else {
            latestSheetCode = nil
            onCode(text)
        }
    }

    nonisolated func captureOutput(_ output: AVCaptureOutput, didOutput sampleBuffer: CMSampleBuffer, from connection: AVCaptureConnection) {
        guard let code = latestSheetCode, ProcessInfo.processInfo.systemUptime - lastQrAt < 0.75,
              let pixelBuffer = CMSampleBufferGetImageBuffer(sampleBuffer)
        else { return }
        CVPixelBufferLockBaseAddress(pixelBuffer, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(pixelBuffer, .readOnly) }
        guard let base = CVPixelBufferGetBaseAddressOfPlane(pixelBuffer, 0) else { return }
        let w = CVPixelBufferGetWidthOfPlane(pixelBuffer, 0)
        let h = CVPixelBufferGetHeightOfPlane(pixelBuffer, 0)
        let stride = CVPixelBufferGetBytesPerRowOfPlane(pixelBuffer, 0)
        var yPlane = [UInt8](repeating: 0, count: w * h)
        let src = base.assumingMemoryBound(to: UInt8.self)
        for row in 0..<h {
            yPlane.withUnsafeMutableBufferPointer { dst in
                dst.baseAddress!.advanced(by: row * w).update(from: src.advanced(by: row * stride), count: w)
            }
        }
        let corners = latestQrCorners.map { Point2D(x: $0.x * Double(w), y: $0.y * Double(h)) }
        let frame = LumaFrame(width: w, height: h, y: yPlane)
        Task { @MainActor [weak self] in
            self?.onSheetFrame?(code, corners, frame)
        }
    }
}
