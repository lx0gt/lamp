import CryptoKit
import Foundation
import Network
import Observation
import Security

/// A light the bridge can stream to: a bulb, or a strip with several pieces.
struct Fixture: Identifiable, Equatable {
    var id: String
    var name: String
    var pieces: Int
}
/// An entertainment area, the way the bridge keeps it.
struct Area: Identifiable, Equatable {
    struct Channel: Equatable {
        var id: Int
        var x: Float
        var y: Float
        var light: String
        var piece: Int
    }
    var id: String
    var name: String
    var channels: [Channel]
}

enum HueTrouble: LocalizedError {
    case press, gone, said(String)
    var errorDescription: String? {
        switch self {
        case .press: "press the button on the bridge"
        case .gone: "can't reach the bridge"
        case .said(let s): s
        }
    }
}

/// The Hue bridge at home: finding it, getting its key, its lights, and telling it to listen to the show.
@MainActor @Observable
final class Bridge {
    struct Key: Codable, Equatable {
        var ip: String
        var port = 443
        var stream = 2100
        /// the app's name for itself, and the key that goes with it
        var user: String
        var secret: String
        /// what the bridge calls this app when it streams
        var app: String
        var area = ""
        /// the certificate it showed when its button was pressed: nobody else on the Wi-Fi can pass for it afterwards
        var cert: String?
    }
    enum State: Equatable {
        case none, looking, press, ready, trouble(String)
    }
    private(set) var key: Key?
    var state = State.none
    var fixtures: [Fixture] = []
    var areas: [Area] = []
    private var task: Task<Void, Never>?
    private let web = Web()

    var area: Area? { areas.first { $0.id == key?.area } ?? areas.first }

    init() {
        key = Safe.load()
        if key != nil { state = .ready }
        web.only = key?.cert
    }

    // MARK: finding and pairing

    /// Looks for a bridge, then waits for its button.
    func pair(ip typed: String? = nil) {
        task?.cancel()
        state = .looking
        task = Task {
            do {
                let (ip, port, stream) = try await find(typed)
                web.only = nil
                state = .press
                for _ in 0..<60 {
                    try Task.checkCancellation()
                    if let k = try await ask(ip, port, stream) {
                        key = k
                        web.only = k.cert
                        try await load()
                        Safe.save(key)
                        state = .ready
                        return
                    }
                    try await Task.sleep(for: .seconds(1))
                }
                state = .trouble("nobody pressed the button")
            } catch is CancellationError {
                state = key == nil ? .none : .ready
            } catch {
                state = .trouble(typed == nil && !(error is HueTrouble) ? "no bridge found on this Wi-Fi" : error.localizedDescription)
            }
        }
    }
    func stop() {
        task?.cancel()
        state = key == nil ? .none : .ready
    }
    /// The bridge isn't where it was: the router may have given it another address.
    func again() async -> Bool {
        guard let k = key, k.cert != nil, k.port == 443, let ip = await Finder.look(for: 6), Web.home(ip), ip != k.ip else { return false }
        guard let (_, r) = try? await web.send(ip, k.port, "GET", "/auth/v1", nil, key: k.user), r.statusCode == 200 else { return false }
        key?.ip = ip
        Safe.save(key)
        return true
    }
    func forget() {
        web.only = nil
        Safe.save(nil)
        (key, areas, fixtures, state) = (nil, [], [], .none)
    }

    private func find(_ typed: String?) async throws -> (String, Int, Int) {
        if let typed, !typed.isEmpty {
            // "192.168.1.20", or with ports of its own for something that only pretends to be a bridge
            let p = typed.split(separator: ":").map(String.init)
            guard Web.home(p[0]) else { throw HueTrouble.said("that isn't an address like 192.168.1.20") }
            return (p[0], p.count > 1 ? Int(p[1]) ?? 443 : 443, p.count > 2 ? Int(p[2]) ?? 2100 : 2100)
        }
        // both at once: the network itself, and Philips' own list of what's on it
        return try await withThrowingTaskGroup(of: String?.self) { g in
            g.addTask { await Finder.look(for: 8) }
            g.addTask {
                struct One: Decodable { var internalipaddress: String }
                guard let (d, _) = try? await URLSession.shared.data(from: URL(string: "https://discovery.meethue.com/")!) else { return nil }
                return (try? JSONDecoder().decode([One].self, from: d))?.first?.internalipaddress
            }
            for try await ip in g {
                if let ip, Web.home(ip) {
                    g.cancelAll()
                    return (ip, 443, 2100)
                }
            }
            throw HueTrouble.said("no bridge found on this Wi-Fi")
        }
    }
    private func ask(_ ip: String, _ port: Int, _ stream: Int) async throws -> Key? {
        let (d, _) = try await web.send(ip, port, "POST", "/api", ["devicetype": "midnite lamp#iphone", "generateclientkey": true], key: nil)
        guard let a = (try JSONSerialization.jsonObject(with: d) as? [[String: Any]])?.first else { throw HueTrouble.gone }
        if let s = a["success"] as? [String: Any], let u = s["username"] as? String, let c = s["clientkey"] as? String {
            let (_, r) = try await web.send(ip, port, "GET", "/auth/v1", nil, key: u)
            // older ones go by the same name for both
            return Key(ip: ip, port: port, stream: stream, user: u, secret: c, app: r.value(forHTTPHeaderField: "hue-application-id") ?? u, cert: web.seen)
        }
        let e = a["error"] as? [String: Any]
        if e?["type"] as? Int == 101 { return nil }
        throw HueTrouble.said(e?["description"] as? String ?? "the bridge said no")
    }

    // MARK: what's there

    private struct List<T: Decodable>: Decodable { var data: [T] }
    private struct Ref: Decodable { var rid: String; var rtype: String }
    private struct Pos: Decodable { var x: Double; var y: Double }
    private struct Device: Decodable {
        struct Meta: Decodable { var name: String }
        var id: String
        var metadata: Meta
    }
    private struct Service: Decodable {
        struct Segments: Decodable { var segments: [Seg] }
        struct Seg: Decodable { var length: Int }
        var id: String
        var owner: Ref
        var renderer: Bool?
        var segments: Segments?
    }
    private struct Conf: Decodable {
        struct Meta: Decodable { var name: String }
        struct Member: Decodable { var service: Ref; var index: Int }
        struct Chan: Decodable { var channel_id: Int; var position: Pos; var members: [Member] }
        var id: String
        var metadata: Meta?
        var name: String?
        var channels: [Chan]
    }
    private func get<T: Decodable>(_ what: String, _: T.Type) async throws -> [T] {
        guard let key else { throw HueTrouble.gone }
        let (d, r) = try await web.send(key.ip, key.port, "GET", "/clip/v2/resource/\(what)", nil, key: key.user)
        guard r.statusCode == 200 else { throw HueTrouble.said(r.statusCode == 403 ? "connect the bridge again" : "the bridge said no (\(r.statusCode))") }
        return try JSONDecoder().decode(List<T>.self, from: d).data
    }
    /// Its lights and areas. Makes an area of all colour lights when there is none.
    func load() async throws {
        let devices = try await get("device", Device.self)
        let names = Dictionary(devices.map { ($0.id, $0.metadata.name) }, uniquingKeysWith: { a, _ in a })
        let services = try await get("entertainment", Service.self).filter { $0.renderer ?? true }
        fixtures = services.map { Fixture(id: $0.id, name: names[$0.owner.rid] ?? "light", pieces: max(1, $0.segments?.segments.count ?? 1)) }.sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
        try await loadAreas()
        if areas.isEmpty, !fixtures.isEmpty { try await make(Array(fixtures.prefix(10))) }
        if let k = key, !areas.contains(where: { $0.id == k.area }) {
            // the one with the most lamps is the one people mean
            choose(areas.max { $0.channels.count < $1.channels.count }?.id ?? "")
        }
    }
    private func loadAreas() async throws {
        areas = try await get("entertainment_configuration", Conf.self).map { c in
            Area(id: c.id, name: c.metadata?.name ?? c.name ?? "area", channels: c.channels.map { h in
                // Hue counts from the back of the room to the front; here far away is up
                Area.Channel(id: h.channel_id, x: Float(h.position.x), y: Float(-h.position.y), light: h.members.first?.service.rid ?? "", piece: h.members.first?.index ?? 0)
            })
        }
    }
    func choose(_ id: String) {
        key?.area = id
        Safe.save(key)
    }
    /// An area of its own on the bridge, called lamp.
    func make(_ with: [Fixture]) async throws {
        guard let key else { throw HueTrouble.gone }
        var places: [[String: Any]] = []
        for (i, f) in with.enumerated() {
            let (x, y) = around((Double(i) + 0.5) / Double(max(1, with.count)))
            let one = { (x: Float, y: Float) -> [String: Any] in ["x": Double(x) * 0.6, "y": Double(-y) * 0.6, "z": 1.0] }
            places.append(["service": ["rid": f.id, "rtype": "entertainment"], "positions": f.pieces > 1 ? [["x": -1.0, "y": 1.0, "z": 1.0], ["x": 1.0, "y": 1.0, "z": 1.0]] : [one(x, y)]])
        }
        let body: [String: Any] = ["type": "entertainment_configuration", "metadata": ["name": "lamp"], "configuration_type": "music", "locations": ["service_locations": places]]
        let (d, r) = try await web.send(key.ip, key.port, "POST", "/clip/v2/resource/entertainment_configuration", body, key: key.user)
        guard (200..<300).contains(r.statusCode) else { throw HueTrouble.said(Self.why(d) ?? "the bridge said no (\(r.statusCode))") }
        let id = (((try? JSONSerialization.jsonObject(with: d)) as? [String: Any])?["data"] as? [[String: Any]])?.first?["rid"] as? String
        try await loadAreas()
        if let id { choose(id) }
    }
    private static func why(_ d: Data) -> String? {
        (((try? JSONSerialization.jsonObject(with: d)) as? [String: Any])?["errors"] as? [[String: Any]])?.first?["description"] as? String
    }

    // MARK: the show

    /// Tells the bridge to listen to us, or to go back to how the lights were.
    func listen(_ on: Bool) async throws {
        guard let key, let area else { throw HueTrouble.gone }
        let (d, r) = try await web.send(key.ip, key.port, "PUT", "/clip/v2/resource/entertainment_configuration/\(area.id)", ["action": on ? "start" : "stop"], key: key.user)
        guard (200..<300).contains(r.statusCode) else { throw HueTrouble.said(Self.why(d) ?? "the bridge said no (\(r.statusCode))") }
    }
}

/// Web requests to the bridge. It signs its own certificate, so that can't be checked the usual way: it has to be the one
/// it showed while pairing, at an address inside your home.
private final class Web: NSObject, URLSessionDelegate, @unchecked Sendable {
    private let lock = NSLock()
    private var last: String?
    private var want: String?
    private var odd = false
    /// the certificate it showed last
    var seen: String? { lock.withLock { last } }
    /// the only one that will do
    var only: String? { get { lock.withLock { want } } set { lock.withLock { want = newValue } } }
    private lazy var session: URLSession = {
        let c = URLSessionConfiguration.ephemeral
        c.timeoutIntervalForRequest = 7
        c.waitsForConnectivity = false
        return URLSession(configuration: c, delegate: self, delegateQueue: nil)
    }()
    static func home(_ ip: String) -> Bool {
        let p = ip.split(separator: ".").compactMap { UInt8($0) }
        guard p.count == 4, ip.split(separator: ".").count == 4 else { return false }
        return p[0] == 10 || p[0] == 127 || p[0] == 192 && p[1] == 168 || p[0] == 172 && (16...31).contains(p[1]) || p[0] == 169 && p[1] == 254
    }
    func urlSession(_ s: URLSession, didReceive c: URLAuthenticationChallenge) async -> (URLSession.AuthChallengeDisposition, URLCredential?) {
        guard c.protectionSpace.authenticationMethod == NSURLAuthenticationMethodServerTrust, let t = c.protectionSpace.serverTrust, Self.home(c.protectionSpace.host) else { return (.performDefaultHandling, nil) }
        let leaf = (SecTrustCopyCertificateChain(t) as? [SecCertificate])?.first
        let print = leaf.map { SHA256.hash(data: SecCertificateCopyData($0) as Data).map { String(format: "%02x", $0) }.joined() }
        let ok = lock.withLock { () -> Bool in
            last = print
            odd = want != nil && want != print
            return !odd
        }
        return ok ? (.useCredential, URLCredential(trust: t)) : (.cancelAuthenticationChallenge, nil)
    }
    func send(_ ip: String, _ port: Int, _ how: String, _ path: String, _ body: [String: Any]?, key: String?) async throws -> (Data, HTTPURLResponse) {
        guard Self.home(ip), let u = URL(string: "https://\(ip):\(port)\(path)") else { throw HueTrouble.gone }
        var r = URLRequest(url: u)
        r.httpMethod = how
        if let key { r.setValue(key, forHTTPHeaderField: "hue-application-key") }
        if let body {
            r.httpBody = try JSONSerialization.data(withJSONObject: body)
            r.setValue("application/json", forHTTPHeaderField: "Content-Type")
        }
        do {
            let (d, a) = try await session.data(for: r)
            guard let a = a as? HTTPURLResponse else { throw HueTrouble.gone }
            return (d, a)
        } catch let e as URLError {
            if lock.withLock({ odd }) { throw HueTrouble.said("connect the bridge again") }
            if e.code == .cancelled { throw e }
            throw HueTrouble.gone
        }
    }
}

/// Looks around on the Wi-Fi. (This is also what makes iOS ask whether lamp may.)
private enum Finder {
    static func look(for seconds: Double) async -> String? {
        let b = NWBrowser(for: .bonjour(type: "_hue._tcp", domain: nil), using: .tcp)
        let found = AsyncStream<NWEndpoint> { c in
            b.browseResultsChangedHandler = { r, _ in r.forEach { c.yield($0.endpoint) } }
            b.stateUpdateHandler = { if case .failed = $0 { c.finish() } }
            b.start(queue: .global())
            DispatchQueue.global().asyncAfter(deadline: .now() + seconds) { c.finish() }
        }
        defer { b.cancel() }
        for await e in found {
            if let ip = await address(of: e) { return ip }
        }
        return nil
    }
    private static func address(of e: NWEndpoint) async -> String? {
        let o = NWProtocolTCP.Options()
        o.connectionTimeout = 3
        let p = NWParameters(tls: nil, tcp: o)
        (p.defaultProtocolStack.internetProtocol as? NWProtocolIP.Options)?.version = .v4
        let c = NWConnection(to: e, using: p)
        defer { c.cancel() }
        return await withCheckedContinuation { k in
            nonisolated(unsafe) var done = false
            let end = { (s: String?) in
                if !done { done = true; k.resume(returning: s) }
            }
            c.stateUpdateHandler = { s in
                switch s {
                case .ready:
                    if case .hostPort(let h, _)? = c.currentPath?.remoteEndpoint { end("\(h)".split(separator: "%").first.map(String.init)) } else { end(nil) }
                case .failed, .cancelled, .waiting: end(nil)
                default: break
                }
            }
            c.start(queue: DispatchQueue(label: "lamp.find"))
        }
    }
}

/// The bridge's key lives in the phone's keychain.
private enum Safe {
    private static let who: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "lamp.hue", kSecAttrAccount as String: "bridge"]
    static func load() -> Bridge.Key? {
        var q = who
        q[kSecReturnData as String] = true
        var out: CFTypeRef?
        guard SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess, let d = out as? Data else { return nil }
        return try? JSONDecoder().decode(Bridge.Key.self, from: d)
    }
    static func save(_ k: Bridge.Key?) {
        SecItemDelete(who as CFDictionary)
        guard let k, let d = try? JSONEncoder().encode(k) else { return }
        var q = who
        q[kSecValueData as String] = d
        q[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlock
        SecItemAdd(q as CFDictionary, nil)
    }
}
