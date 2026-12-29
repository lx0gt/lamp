import AVFoundation
import Observation
import ShazamKit
import UIKit
#if canImport(MusicUnderstanding)
import MusicUnderstanding
#endif

/// Gets to know a song, best source first, and keeps what it found: next time it's there from the first beat.
@MainActor @Observable
final class Learn {
    private(set) var facts = Facts()
    private(set) var busy = false
    private let light: Light
    private var now: Task<Void, Never>?
    private var ahead: Task<Void, Never>?
    private var key = ""

    init(_ l: Light) { light = l }

    /// What's worth keeping of a song.
    struct Notes: Codable {
        var about: About
        var heard: Heard?
        /// what the engine measured
        var kept: Data?
        /// all of it was heard, nothing's guessed
        var whole = false
    }
    /// What Apple's ear heard, in the engine's words.
    struct Heard: Codable {
        var from: Double = 0
        var seconds: Double = 0
        var bpm: Double?
        var beats: [Double] = []
        var bars: [Double] = []
        var sections: [[Double]] = []
        var pace: [[Double]] = []
        var minor: Bool?
        var voice: [[Double]] = []
        var drums: [[Double]] = []
        var loud: [Double] = []
    }

    func song(_ t: Track?) {
        now?.cancel()
        guard let t else { return }
        key = t.id
        busy = true
        let light = light
        now = Task {
            var about = About(key: t.id, title: t.title, who: t.who, genre: t.genre, seconds: t.seconds)
            if let n = Shelf.load(t.id) {
                // known already
                await run { light.song(n.about, fresh: true); if let k = n.kept { _ = light.remember(k) }; if let h = n.heard { light.heard(h) } }
                tell(t.id)
                busy = false
                return
            }
            await run { [about] in light.song(about, fresh: true) }
            tell(t.id)
            // everything at once, each shows as soon as it's there
            async let cover = Cover.colours(t.art)
            async let words = Words.find(t)
            async let sound = Self.listen(t)
            about.cover = await cover
            await put(about)
            (about.lyrics, about.words) = await words
            await put(about)
            let s = await sound
            guard !Task.isCancelled, key == t.id else { return }
            if let s {
                await run {
                    light.sound(s.pcm, rate: s.rate, at: s.at)
                    if let h = s.heard { light.heard(h) }
                }
                tell(t.id)
            }
            guard !Task.isCancelled, key == t.id else { return }
            if s != nil || !about.lyrics.isEmpty {
                let kept = await get { light.keep() }
                Shelf.save(t.id, Notes(about: about, heard: s?.heard, kept: s == nil ? nil : kept, whole: t.file != nil))
            }
            busy = false
        }
    }
    /// The microphone has heard all of the song: that's better than anything else.
    func whole() {
        let (k, light) = (key, light)
        tell(k)
        Task {
            guard var n = Shelf.load(k), !n.whole else { return }
            n.kept = await get { light.keep() }
            (n.whole, n.heard) = (true, nil)
            Shelf.save(k, n)
        }
    }
    func tell(_ k: String) {
        guard k == key else { return }
        let f = light.facts()
        if f != facts { facts = f }
    }
    private func put(_ a: About) async {
        guard !Task.isCancelled, key == a.key else { return }
        let light = light
        await run { light.song(a, fresh: false) }
        tell(a.key)
    }
    private func run(_ f: @escaping @Sendable () -> Void) async {
        await withCheckedContinuation { c in light.desk.async { f(); c.resume() } }
    }
    private func get<T: Sendable>(_ f: @escaping @Sendable () -> T) async -> T {
        await withCheckedContinuation { c in light.desk.async { c.resume(returning: f()) } }
    }

    // MARK: sound

    struct Piece {
        var pcm: [Float]
        var rate: Double
        /// where in the song it's from
        var at: Double?
        var heard: Heard?
    }
    /// Half a minute of it, or all of it when it's your own file.
    private static func listen(_ t: Track) async -> Piece? {
        var url = t.file
        var gone: URL?
        if url == nil, let p = t.preview {
            guard let (f, _) = try? await URLSession.shared.download(from: p) else { return nil }
            let to = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".m4a")
            try? FileManager.default.moveItem(at: f, to: to)
            (url, gone) = (to, to)
        }
        defer { if let gone { try? FileManager.default.removeItem(at: gone) } }
        guard let url, let (pcm, rate) = await Task.detached(operation: { read(url) }).value else { return nil }
        let at = t.file != nil ? 0 : await place(pcm, rate)
        var heard = await apple(url)
        if at == nil {
            // how fast and in which key it is stays true wherever that was
            heard = heard.map { Heard(bpm: $0.bpm, minor: $0.minor) }
        }
        heard?.from = at ?? 0
        return Piece(pcm: pcm, rate: rate, at: at, heard: heard)
    }
    /// One channel, 44100 a second.
    nonisolated static func read(_ url: URL) -> ([Float], Double)? {
        guard let f = try? AVAudioFile(forReading: url), let to = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: 44100, channels: 1, interleaved: false), let c = AVAudioConverter(from: f.processingFormat, to: to) else { return nil }
        var out: [Float] = []
        var over = false
        while !over {
            guard let b = AVAudioPCMBuffer(pcmFormat: to, frameCapacity: 16384) else { break }
            var e: NSError?
            let s = c.convert(to: b, error: &e) { n, state in
                guard f.framePosition < f.length, let i = AVAudioPCMBuffer(pcmFormat: f.processingFormat, frameCapacity: n), (try? f.read(into: i, frameCount: n)) != nil, i.frameLength > 0 else {
                    state.pointee = .endOfStream
                    return nil
                }
                state.pointee = .haveData
                return i
            }
            if b.frameLength > 0, let p = b.floatChannelData?[0] { out.append(contentsOf: UnsafeBufferPointer(start: p, count: Int(b.frameLength))) }
            over = s != .haveData || b.frameLength == 0
        }
        return out.count > 44100 ? (out, 44100) : nil
    }
    /// Shazam knows which second of a song it hears: that's where the half minute is from. Asked twice, ten seconds
    /// apart; when both say the same it's true.
    private static func place(_ pcm: [Float], _ rate: Double) async -> Double? {
        var said: [Double] = []
        for skip in [0.0, 11.0, 18.0] {
            if let a = await one(pcm, rate, skip) {
                let a = a - skip
                if let b = said.first(where: { abs($0 - a) < 0.12 }) { return max(0, (a + b) / 2) }
                said.append(a)
            }
        }
        return nil
    }
    private static func one(_ pcm: [Float], _ rate: Double, _ skip: Double) async -> Double? {
        let a = Int(skip * rate), n = min(Int(10 * rate), pcm.count - a)
        guard n > Int(4 * rate), let f = AVAudioFormat(standardFormatWithSampleRate: rate, channels: 1), let b = AVAudioPCMBuffer(pcmFormat: f, frameCapacity: AVAudioFrameCount(n)) else { return nil }
        b.frameLength = AVAudioFrameCount(n)
        pcm.withUnsafeBufferPointer { b.floatChannelData![0].update(from: $0.baseAddress! + a, count: n) }
        let g = SHSignatureGenerator()
        guard (try? g.append(b, at: nil)) != nil else { return nil }
        if case .match(let m) = await SHSession().result(from: g.signature()), let i = m.mediaItems.first { return i.matchOffset }
        return nil
    }
    private static func apple(_ url: URL) async -> Heard? {
        #if canImport(MusicUnderstanding)
        if #available(iOS 27.0, *) {
            let asset = AVURLAsset(url: url, options: [AVURLAssetPreferPreciseDurationAndTimingKey: true])
            guard let s = try? await MusicUnderstandingSession(asset: asset), let r = try? await s.analyze() else { return nil }
            var h = Heard()
            h.seconds = (try? await asset.load(.duration).seconds) ?? 0
            if let y = r.rhythm {
                h.bpm = y.beatsPerMinute.map(Double.init)
                h.beats = y.beats.map(\.seconds)
                h.bars = y.bars.map(\.seconds)
            }
            h.sections = r.structure?.sections.map { [$0.start.seconds, $0.end.seconds] } ?? []
            h.pace = r.pace?.ranges.map { [$0.range.start.seconds, $0.range.end.seconds, $0.value] } ?? []
            if let k = r.key?.ranges.max(by: { $0.range.duration < $1.range.duration }) { h.minor = k.value.mode == .minor }
            for (i, v) in r.instrumentActivity?.ranges ?? [:] {
                let v = v.map { [$0.start.seconds, $0.end.seconds] }
                if i.rawValue.hasPrefix("vocal") { h.voice = v } else if i.rawValue.hasPrefix("drum") { h.drums = v }
            }
            return h
        }
        #endif
        return nil
    }

    /// The next ones in a list are looked at before they play.
    func ahead(_ tracks: [Track]) {
        ahead?.cancel()
        ahead = Task(priority: .utility) {
            for t in tracks where Shelf.load(t.id) == nil {
                try? await Task.sleep(for: .seconds(4))
                if Task.isCancelled { return }
                let own = Light()
                var a = About(key: t.id, title: t.title, who: t.who, genre: t.genre, seconds: t.seconds)
                a.cover = await Cover.colours(t.art)
                (a.lyrics, a.words) = await Words.find(t)
                let s = await Self.listen(t)
                if Task.isCancelled || s == nil && a.lyrics.isEmpty { continue }
                let about = a
                let kept: Data? = await withCheckedContinuation { c in
                    own.desk.async {
                        own.song(about, fresh: true)
                        if let s { own.sound(s.pcm, rate: s.rate, at: s.at) }
                        c.resume(returning: s == nil ? nil : own.keep())
                    }
                }
                Shelf.save(t.id, Notes(about: a, heard: s?.heard, kept: kept))
            }
        }
    }
}

/// Notes about songs, one file each, the oldest thrown away when there are too many.
enum Shelf {
    private static let dir: URL = {
        let d = URL.cachesDirectory.appendingPathComponent("songs", isDirectory: true)
        try? FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
        return d
    }()
    private static func file(_ k: String) -> URL { dir.appendingPathComponent(String(k.map { $0.isLetter || $0.isNumber ? $0 : "-" }) + ".2") }
    static func load(_ k: String) -> Learn.Notes? {
        guard let d = try? (Data(contentsOf: file(k)) as NSData).decompressed(using: .lzfse) as Data else { return nil }
        return try? PropertyListDecoder().decode(Learn.Notes.self, from: d)
    }
    static func save(_ k: String, _ n: Learn.Notes) {
        let e = PropertyListEncoder()
        e.outputFormat = .binary
        guard let d = try? e.encode(n), let z = try? (d as NSData).compressed(using: .lzfse) else { return }
        try? z.write(to: file(k), options: .atomic)
        let all = (try? FileManager.default.contentsOfDirectory(at: dir, includingPropertiesForKeys: [.contentModificationDateKey])) ?? []
        guard all.count > 600 else { return }
        let when = { (u: URL) in (try? u.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast }
        all.sorted { when($0) < when($1) }.prefix(100).forEach { try? FileManager.default.removeItem(at: $0) }
    }
}

/// Lyrics with their times, from LRCLIB, which anybody may use. They're only read to know the song: when somebody sings,
/// which part comes back, and which words can be shown with a lamp.
enum Words {
    private struct Hit: Decodable {
        var duration: Double?
        var syncedLyrics: String?
        var lyricsfile: String?
        var both: (String, String)? { syncedLyrics.flatMap { $0.isEmpty ? nil : ($0, lyricsfile ?? "") } }
    }
    static func find(_ t: Track) async -> (String, String) {
        guard !t.title.isEmpty, t.file == nil else { return ("", "") }
        let ask = { (path: String, q: [String: String]) async -> Data? in
            var c = URLComponents(string: "https://lrclib.net/api/\(path)")!
            c.queryItems = q.map { URLQueryItem(name: $0.key, value: $0.value) }
            var r = URLRequest(url: c.url!, timeoutInterval: 9)
            r.setValue("midnite lamp for iPhone (https://github.com/lx0gt/lamp)", forHTTPHeaderField: "User-Agent")
            guard let (d, a) = try? await URLSession.shared.data(for: r), (a as? HTTPURLResponse)?.statusCode == 200 else { return nil }
            return d
        }
        // "Song (feat. Somebody) - Remastered" is called "Song" there
        let name = t.title.replacing(#/\s*[\(\[](feat|ft|with)[^\)\]]*[\)\]]/#.ignoresCase(), with: "").replacing(#/\s+-\s+(remaster|single|radio).*/#.ignoresCase(), with: "")
        let who = t.who.split(whereSeparator: { ",&".contains($0) }).first.map { $0.trimmingCharacters(in: .whitespaces) } ?? t.who
        if let d = await ask("get", ["track_name": name, "artist_name": t.who, "album_name": t.album, "duration": String(Int(t.seconds.rounded()))]), let h = try? JSONDecoder().decode(Hit.self, from: d), let l = h.both { return l }
        guard let d = await ask("search", ["track_name": name, "artist_name": who]), let all = try? JSONDecoder().decode([Hit].self, from: d) else { return ("", "") }
        // another version has other times
        let same = all.filter { $0.both != nil && abs(($0.duration ?? 0) - t.seconds) < 3 }
        return (same.first { $0.lyricsfile?.contains("words:") == true } ?? same.first)?.both ?? ("", "")
    }
}

/// The colours a cover is made of.
enum Cover {
    static func colours(_ u: URL?) async -> [UInt32] {
        guard let u, let (d, _) = try? await URLSession.shared.data(from: u), let i = UIImage(data: d)?.cgImage else { return [] }
        return await Task.detached { of(i) }.value
    }
    static func of(_ i: CGImage) -> [UInt32] {
        let n = 48
        var px = [UInt8](repeating: 0, count: n * n * 4)
        guard let c = CGContext(data: &px, width: n, height: n, bitsPerComponent: 8, bytesPerRow: n * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { return [] }
        c.interpolationQuality = .medium
        c.draw(i, in: CGRect(x: 0, y: 0, width: n, height: n))
        // sorted by hue and brightness into boxes; what's colourful counts more than what's big
        var box: [Int: (w: Float, r: Float, g: Float, b: Float)] = [:]
        for k in 0..<n * n {
            let (r, g, b) = (Float(px[k * 4]) / 255, Float(px[k * 4 + 1]) / 255, Float(px[k * 4 + 2]) / 255)
            let (hi, lo) = (max(r, g, b), min(r, g, b))
            let sat = hi > 0 ? (hi - lo) / hi : 0
            var h: CGFloat = 0
            UIColor(red: CGFloat(r), green: CGFloat(g), blue: CGFloat(b), alpha: 1).getHue(&h, saturation: nil, brightness: nil, alpha: nil)
            let id = sat * hi < 0.12 ? 100 + Int(hi * 3) : Int(h * 14)
            let w = 0.12 + sat * hi
            var o = box[id] ?? (0, 0, 0, 0)
            o = (o.w + w, o.r + r * w, o.g + g * w, o.b + b * w)
            box[id] = o
        }
        return box.values.sorted { $0.w > $1.w }.prefix(6).map { o in [o.r, o.g, o.b].reduce(UInt32(0)) { $0 << 8 | UInt32(max(0, min(255, $1 / o.w * 255))) } }
    }
}
