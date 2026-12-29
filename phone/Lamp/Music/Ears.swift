import AVFoundation
import MusicKit
import Observation
import QuartzCore
import ShazamKit

/// The microphone: for music that plays somewhere else in the room, and to know a song by heart after it was heard once.
@MainActor @Observable
final class Ears: NSObject {
    private(set) var on = false
    var trouble: String?
    /// Shazam knew it: what, and where in it that was
    var found: ((Track, Double) -> Void)?
    /// the song's time right now, if one is playing here
    var time: (() -> Double?)?
    /// every bit of the song has been heard
    var whole: (() -> Void)?

    private let light: Light
    private let engine = AVAudioEngine()
    private var shazam: SHSession?
    private var last = ""

    init(_ l: Light) {
        light = l
        super.init()
        NotificationCenter.default.addObserver(forName: .AVAudioEngineConfigurationChange, object: engine, queue: .main) { [weak self] _ in
            // headphones came or went
            Task { @MainActor in if let s = self, s.on { s.stop(); await s.start() } }
        }
    }
    func start() async {
        guard !on else { return }
        guard await AVAudioApplication.requestRecordPermission() else {
            trouble = "Allow the microphone for lamp in Settings."
            return
        }
        do {
            let s = AVAudioSession.sharedInstance()
            try s.setCategory(.playAndRecord, mode: .default, options: [.mixWithOthers, .defaultToSpeaker, .allowBluetoothA2DP])
            try s.setActive(true)
            let f = engine.inputNode.outputFormat(forBus: 0)
            guard f.sampleRate > 0 else { throw CocoaError(.featureUnsupported) }
            let session = SHSession()
            session.delegate = self
            shazam = session
            let light = light
            engine.inputNode.installTap(onBus: 0, bufferSize: 2048, format: f) { [weak self] b, t in
                session.matchStreamingBuffer(b, at: t)
                guard let p = b.floatChannelData?[0] else { return }
                let copy = Array(UnsafeBufferPointer(start: p, count: Int(b.frameLength)))
                // when the first of these was in the air
                let ago = CACurrentMediaTime() - AVAudioTime.seconds(forHostTime: t.hostTime)
                Task { @MainActor in
                    guard let self, self.on else { return }
                    let at = self.time?().map { $0 - ago }
                    light.desk.async {
                        let done = copy.withUnsafeBufferPointer { light.mic($0, rate: f.sampleRate, at: at) }
                        if done { Task { @MainActor in self.whole?() } }
                    }
                }
            }
            try engine.start()
            (on, last) = (true, "")
        } catch {
            engine.inputNode.removeTap(onBus: 0)
            trouble = "the microphone isn't free right now"
        }
    }
    func stop() {
        guard on else { return }
        engine.inputNode.removeTap(onBus: 0)
        engine.stop()
        (shazam, on) = (nil, false)
    }
}
extension Ears: SHSessionDelegate {
    nonisolated func session(_ s: SHSession, didFind m: SHMatch) {
        guard let i = m.mediaItems.first else { return }
        let at = i.predictedCurrentMatchOffset
        let when = CACurrentMediaTime()
        let t = Track(id: i.appleMusicID ?? i.shazamID ?? i.title ?? "", title: i.title ?? "", who: i.artist ?? "", genre: i.genres.joined(separator: ", "), art: i.artworkURL)
        Task { @MainActor in
            var t = t
            if t.id != last, let id = i.appleMusicID {
                // the shop knows how long it is, and has half a minute of it
                let r = MusicCatalogResourceRequest<Song>(matching: \.id, equalTo: MusicItemID(id))
                if let s = try? await r.response().items.first { t = Track(s) }
            }
            last = t.id
            found?(t, at + CACurrentMediaTime() - when)
        }
    }
}
