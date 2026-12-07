import Foundation
import Network
import XCTest

/// A TCP forwarder between the app and the devserver that the test can cut and restore while the app runs:
/// the simulator has no airplane-mode switch for tests and the devserver is not the test's to stop, so the
/// app is pointed at this proxy (`AppLaunch(connection: .url(proxy.apiURL))`) instead of at the devserver.
/// `cut()` closes every open connection and stops listening, so the next request is refused at once, as it is
/// when the server is down; `restore()` listens again on the same port, so a relaunched app (or the running
/// one) finds the school again. Network.framework listener of the test runner, which shares the simulator's
/// loopback with the app.
final class ConnectionProxy: @unchecked Sendable {
    private let queue = DispatchQueue(label: "com.manbitna.uitests.proxy")
    private let upstream: NWEndpoint
    private let pathPrefix: String
    private var listener: NWListener?
    private var connections: [NWConnection] = []
    private var port: NWEndpoint.Port?


    /// Forwards to the devserver named by `MANBITNA_TEST_API_URL`.
    init() throws {
        guard let api = TestServer.apiURL, let host = api.host, let port = api.port.flatMap({ NWEndpoint.Port(rawValue: UInt16($0)) }) else {
            throw XCTSkip("MANBITNA_TEST_API_URL is not set to a devserver with a port")
        }
        upstream = .hostPort(host: NWEndpoint.Host(host), port: port)
        pathPrefix = api.path
    }

    /// The API base the app is launched with.
    var apiURL: URL {
        URL(string: "http://127.0.0.1:\(queue.sync { port?.rawValue ?? 0 })\(pathPrefix)")!
    }

    /// Starts listening (on the same port after the first time).
    func start() throws {
        let ready = DispatchSemaphore(value: 0)
        try queue.sync {
            guard listener == nil else {
                ready.signal()
                return
            }
            let parameters = NWParameters.tcp
            parameters.allowLocalEndpointReuse = true
            let listener = if let port { try NWListener(using: parameters, on: port) } else { try NWListener(using: parameters) }
            listener.stateUpdateHandler = { [weak self, weak listener] state in
                switch state {
                case .ready:
                    self?.port = listener?.port
                    ready.signal()
                case .failed:
                    self?.listener = nil
                    ready.signal()
                default:
                    break
                }
            }
            listener.newConnectionHandler = { [weak self] client in self?.accept(client) }
            listener.start(queue: queue)
            self.listener = listener
        }
        guard ready.wait(timeout: .now() + 10) == .success, queue.sync(execute: { listener != nil && port != nil }) else {
            throw ProxyError.notListening
        }
    }

    enum ProxyError: Error, CustomStringConvertible {
        case notListening
        var description: String { "the connection proxy could not listen" }
    }

    /// No connection: open ones are closed, new ones refused.
    func cut() {
        queue.sync {
            listener?.cancel()
            listener = nil
            connections.forEach { $0.cancel() }
            connections.removeAll()
        }
    }

    /// The connection is back.
    func restore() throws {
        try start()
    }

    func stop() {
        cut()
    }

    private func accept(_ client: NWConnection) {
        let server = NWConnection(to: upstream, using: .tcp)
        connections += [client, server]
        client.stateUpdateHandler = { [weak self] state in
            if case .failed = state { self?.close(client, server) }
            if case .cancelled = state { self?.close(client, server) }
        }
        server.stateUpdateHandler = { [weak self] state in
            if case .failed = state { self?.close(client, server) }
            if case .cancelled = state { self?.close(client, server) }
        }
        client.start(queue: queue)
        server.start(queue: queue)
        pipe(from: client, to: server)
        pipe(from: server, to: client)
    }

    private func pipe(from source: NWConnection, to sink: NWConnection) {
        source.receive(minimumIncompleteLength: 1, maximumLength: 64 * 1024) { [weak self] data, _, complete, error in
            if let data, !data.isEmpty {
                sink.send(content: data, completion: .contentProcessed { _ in })
            }
            if complete || error != nil {
                self?.close(source, sink)
            } else {
                self?.pipe(from: source, to: sink)
            }
        }
    }

    private func close(_ first: NWConnection, _ second: NWConnection) {
        first.cancel()
        second.cancel()
        connections.removeAll { $0 === first || $0 === second }
    }
}
