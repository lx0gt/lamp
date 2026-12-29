import Foundation

/// One lamp, or a piece of a strip, where it hangs: seen from below, -1 left .. 1 right, -1 far .. 1 near.
struct Spot: Codable, Equatable, Identifiable {
    var id: Int
    var x: Float
    var y: Float
    var strip = false
}

/// How you like it. The names are the engine's.
struct Look: Codable, Equatable {
    var bright: Float = 0.8
    var dark: Float = 0.8
    var fade: Float = 0.4
    /// a move by its name, or empty: whatever fits
    var only = ""
    var colours: [UInt32] = []
    var words = true

    static let moves = ["", "count", "roll", "round", "cross", "ripple", "inward", "sweep", "sides", "slam", "burst", "swing", "quake", "rain", "heart", "lone", "wander", "tide", "swell", "candle", "stars"]
}

/// What a shop says about a song.
struct About: Codable, Equatable {
    var key = ""
    var title = ""
    var who = ""
    var genre = ""
    var seconds: Double = 0
    var cover: [UInt32] = []
    var lyrics = ""
    /// the same with a time for every word
    var words = ""
}

/// What the engine makes of the song.
struct Facts: Codable, Equatable {
    struct Part: Codable, Equatable {
        var from: Double
        var to: Double
        var kind: String
        var size: Double
    }
    struct Drop: Codable, Equatable {
        var at: Double
        var power: Double
    }
    var key = ""
    var bpm: Double = 0
    var name = ""
    var sure = false
    var parts: [Part] = []
    var drops: [Drop] = []
    var colours: [UInt32] = []
    var doing = ""
    var line = 0
    var why = ""
}

/// The light engine. It has a thread of its own that runs the show, so a busy screen never makes the lamps stutter.
final class Light: @unchecked Sendable {
    private let p = lamp_new()
    /// what takes a while: working out a song
    let desk = DispatchQueue(label: "lamp.desk", qos: .userInitiated)

    deinit { lamp_free(p) }

    private func json<T: Encodable>(_ v: T) -> String {
        (try? JSONEncoder().encode(v)).flatMap { String(data: $0, encoding: .utf8) } ?? "{}"
    }
    func room(_ s: [Spot]) { _ = lamp_room(p, json(s)) }
    func look(_ l: Look, early: Float) { _ = lamp_look(p, json(l), early) }
    func clock(_ t: Double, playing: Bool) { lamp_clock(p, Float(t), playing) }
    func point(_ id: Int?) { lamp_point(p, Int32(id ?? -1)) }
    /// red, green, blue and how bright, for each lamp in the order they were given
    func lit(_ out: inout [Float]) -> Int { out.withUnsafeMutableBufferPointer { lamp_lit(p, $0.baseAddress, $0.count / 4) } }

    func facts() -> Facts {
        guard let c = lamp_facts(p) else { return Facts() }
        defer { lamp_text_free(c) }
        return (try? JSONDecoder().decode(Facts.self, from: Data(bytes: c, count: strlen(c)))) ?? Facts()
    }
    func open(ip: String, port: UInt16 = 2100, who: String, key: String, area: String) { lamp_open(p, ip, port, who, key, area) }
    func close() { lamp_close(p) }
    var line: Int { Int(lamp_line(p)) }

    // these take a while: call them from `desk`
    func song(_ a: About, fresh: Bool) { _ = lamp_song(p, json(a), fresh) }
    func sound(_ s: [Float], rate: Double, at: Double?) { _ = s.withUnsafeBufferPointer { lamp_sound(p, $0.baseAddress, $0.count, Float(rate), Float(at ?? -1)) } }
    func heard<T: Encodable>(_ h: T) { _ = lamp_heard(p, json(h)) }
    func mic(_ s: UnsafeBufferPointer<Float>, rate: Double, at: Double?) -> Bool { lamp_mic(p, s.baseAddress, s.count, Float(rate), Float(at ?? -1)) }
    func keep() -> Data {
        var d = Data(count: lamp_keep(p, nil, 0))
        let n = d.count
        _ = d.withUnsafeMutableBytes { lamp_keep(p, $0.bindMemory(to: UInt8.self).baseAddress, n) }
        return d
    }
    func remember(_ d: Data) -> Bool { d.withUnsafeBytes { lamp_remember(p, $0.bindMemory(to: UInt8.self).baseAddress, d.count) } }
}

/// A point on the edge of a square, 0..1 clockwise from the far left corner.
func around(_ k: Double) -> (Float, Float) {
    let k = (k - k.rounded(.down)) * 4
    let f = Float(k - k.rounded(.down)) * 2 - 1
    switch Int(k) {
    case 0: return (f, -1)
    case 1: return (1, f)
    case 2: return (-f, 1)
    default: return (-1, -f)
    }
}
