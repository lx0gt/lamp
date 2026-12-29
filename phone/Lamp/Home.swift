import AVFoundation
import Observation
import SwiftUI

/// Everything together: the song, the lamps, and the line between them.
@MainActor @Observable
final class Home {
    let light = Light()
    let bridge = Bridge()
    let player = Player()
    let learn: Learn
    let ears: Ears
    private let awake = Awake()

    var look: Look { didSet { if look != oldValue { save("look", look); tell() } } }
    /// how much sooner the lamps get it than you hear it, in seconds
    var early: Double { didSet { UserDefaults.standard.set(early, forKey: "early"); tell() } }
    /// where the lamps hang
    private(set) var spots: [Spot] = []
    /// the lamps follow the music
    private(set) var on = false
    private(set) var opening = false
    var trouble: String?

    private var seen: String?
    private var tick: Task<Void, Never>?
    private var tries = 0

    init() {
        look = Self.load("look") ?? Look()
        early = UserDefaults.standard.object(forKey: "early") as? Double ?? 0.06
        learn = Learn(light)
        ears = Ears(light)
        ears.time = { [weak player] in player.flatMap { $0.playing && ($0.from == .music || $0.from == .file) ? $0.time : nil } }
        ears.whole = { [weak learn] in learn?.whole() }
        ears.found = { [weak player] t, at in if player?.playing != true || player?.from == .room { player?.room(t, at: at) } }
        place()
        tell()
        tick = Task { [weak self] in
            while !Task.isCancelled {
                self?.go()
                try? await Task.sleep(for: .milliseconds(100))
            }
        }
        if bridge.key != nil { Task { await refresh(quietly: true) } }
    }
    private static func load<T: Decodable>(_ k: String) -> T? { UserDefaults.standard.data(forKey: k).flatMap { try? JSONDecoder().decode(T.self, from: $0) } }
    private func save<T: Encodable>(_ k: String, _ v: T) { UserDefaults.standard.set(try? JSONEncoder().encode(v), forKey: k) }
    private func tell() { light.look(look, early: Float(early)) }

    private func go() {
        light.clock(player.time, playing: player.playing)
        if player.track?.id != seen {
            seen = player.track?.id
            learn.song(player.track)
            learn.ahead(player.next.map(Track.init))
        }
        guard on else { return }
        switch light.line {
        case 2: (opening, tries) = (false, 0)
        case 3 where !opening || tries > 0:
            // somebody else took the lamps, or the Wi-Fi was gone for a moment
            tries += 1
            if tries > 3 {
                trouble = light.facts().why
                Task { await lights(false) }
            } else { Task { try? await Task.sleep(for: .seconds(1)); if on { await open() } } }
            opening = true
        default: break
        }
    }

    // MARK: lamps

    /// Quietly: you may just not be home.
    func refresh(quietly: Bool = false) async {
        do {
            try await bridge.load()
            place()
        } catch { if !quietly { trouble = error.localizedDescription } }
    }
    /// Where everything hangs: as you put it, or as the bridge has it.
    func place() {
        guard let a = bridge.area else {
            // nothing connected yet: a dice and a strip, so there's something to look at
            spots = Self.sample
            return light.room(spots)
        }
        let kept: [Spot]? = Self.load("room." + a.id)
        if let kept, Set(kept.map(\.id)) == Set(a.channels.map(\.id)) { spots = kept } else { spots = Self.guess(a, bridge.fixtures) }
        light.room(spots)
    }
    static let sample: [Spot] = {
        let five: [(Float, Float)] = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5), (0, 0)]
        var s: [Spot] = []
        for (i, p) in five.enumerated() { s.append(Spot(id: i, x: p.0, y: p.1)) }
        for i in 0..<12 {
            let p = around((Double(i) + 0.5) / 12)
            s.append(Spot(id: 5 + i, x: p.0, y: p.1, strip: true))
        }
        return s
    }()
    static func guess(_ a: Area, _ f: [Fixture]) -> [Spot] {
        let many = Dictionary(grouping: a.channels, by: \.light)
        let strip = { (c: Area.Channel) in (many[c.light]?.count ?? 1) > 1 || (f.first { $0.id == c.light }?.pieces ?? 1) > 1 }
        let belt = a.channels.filter(strip).sorted { ($0.light, $0.piece) < ($1.light, $1.piece) }
        return a.channels.map { c in
            guard let i = belt.firstIndex(of: c) else { return Spot(id: c.id, x: c.x, y: c.y) }
            let (x, y) = around((Double(i) + 0.5) / Double(belt.count))
            return Spot(id: c.id, x: x, y: y, strip: true)
        }
    }
    func put(_ s: [Spot]) {
        spots = s
        light.room(s)
        if let a = bridge.area { save("room." + a.id, s) }
    }

    /// Lights on or off.
    func lights(_ want: Bool) async {
        guard want != on else { return }
        if want {
            guard bridge.key != nil else { return }
            (on, tries, trouble) = (true, 0, nil)
            await open()
        } else {
            on = false
            opening = false
            light.close()
            try? await bridge.listen(false)
        }
        keepAwake()
    }
    private func open() async {
        opening = true
        let ask = { [self] in
            if bridge.areas.isEmpty { try await bridge.load(); place() }
            try await bridge.listen(true)
        }
        do {
            do { try await ask() } catch HueTrouble.gone {
                // slow to answer, or it has another address now
                _ = await bridge.again()
                guard on else { return }
                try await ask()
            }
            guard on, let k = bridge.key, let a = bridge.area else { return }
            light.open(ip: k.ip, port: UInt16(k.stream), who: k.app, key: k.secret, area: a.id)
            // give it a moment before anybody asks how it went
            try? await Task.sleep(for: .milliseconds(200))
            if light.line != 3 { opening = false }
        } catch {
            trouble = error.localizedDescription
            (on, opening) = (false, false)
            keepAwake()
        }
    }
    func listen(_ want: Bool) async {
        if want { await ears.start() } else { ears.stop(); player.quiet() }
        if let t = ears.trouble { trouble = t; ears.trouble = nil }
        keepAwake()
    }
    /// A locked phone would stop the show: as long as the lamps are on, lamp stays awake.
    private func keepAwake() { if on && !ears.on { awake.start() } else { awake.stop() } }
}

/// Plays nothing, quietly, next to whatever's playing.
@MainActor
final class Awake {
    private let engine = AVAudioEngine()
    private let node = AVAudioPlayerNode()
    init() { engine.attach(node) }
    func start() {
        guard !engine.isRunning else { return }
        let s = AVAudioSession.sharedInstance()
        try? s.setCategory(.playback, options: .mixWithOthers)
        try? s.setActive(true)
        let f = AVAudioFormat(standardFormatWithSampleRate: 44100, channels: 1)!
        engine.connect(node, to: engine.mainMixerNode, format: f)
        guard let b = AVAudioPCMBuffer(pcmFormat: f, frameCapacity: 44100) else { return }
        b.frameLength = 44100
        try? engine.start()
        guard engine.isRunning else { return }
        node.scheduleBuffer(b, at: nil, options: .loops)
        node.play()
    }
    func stop() {
        node.stop()
        engine.stop()
    }
}
