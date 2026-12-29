import AVFoundation
import MediaPlayer
import MusicKit
import Observation
import SwiftUI

/// A song, wherever it comes from.
struct Track: Equatable, Identifiable {
    var id: String
    var title: String
    var who: String
    var album = ""
    var genre = ""
    var seconds: Double = 0
    var art: URL?
    /// half a minute anybody may hear
    var preview: URL?
    /// a file on this phone: all of it can be looked at
    var file: URL?
}

/// Plays music, or follows what the Music app plays.
@MainActor @Observable
final class Player {
    enum From { case nothing, music, file, room }
    private(set) var track: Track?
    private(set) var playing = false
    private(set) var from = From.nothing
    /// the last time somebody looked, and what the song's time was then
    private var mark = (t: 0.0, at: CACurrentMediaTime())
    var allowed = MusicAuthorization.currentStatus == .authorized
    var trouble: String?

    private let music = SystemMusicPlayer.shared
    private var local: AVAudioPlayer?
    private var entry: String?
    private var ticking: Task<Void, Never>?
    /// what comes after it, when it was started from a list here
    private(set) var next: [Song] = []

    /// Where the song is right now.
    var time: Double { mark.t + (playing ? CACurrentMediaTime() - mark.at : 0) }

    init() {
        ticking = Task { [weak self] in
            while !Task.isCancelled {
                await self?.look()
                try? await Task.sleep(for: .milliseconds(250))
            }
        }
    }
    func allow() async {
        allowed = await MusicAuthorization.request() == .authorized
        if !allowed { trouble = "Allow Apple Music for lamp in Settings." }
    }

    private func look() async {
        switch from {
        case .file:
            guard let l = local else { return }
            mark = (l.currentTime, CACurrentMediaTime())
            if playing != l.isPlaying { playing = l.isPlaying }
        case .room: break
        case .nothing, .music:
            guard allowed else { return }
            let on = music.state.playbackStatus == .playing
            guard let e = music.queue.currentEntry else {
                if on == false, playing { playing = false }
                return
            }
            if on, from == .nothing { from = .music }
            guard from == .music || track == nil else { return }
            let t = music.playbackTime
            // its clock ticks coarsely: only a real jump moves ours at once
            if !playing || !on || abs(time - t) > 0.35 || e.id != entry { mark = (t, CACurrentMediaTime()) } else { mark = (time + (t - time) * 0.1, CACurrentMediaTime()) }
            if playing != on { playing = on }
            if e.id != entry {
                entry = e.id
                from = .music
                track = await Self.track(e)
            }
        }
    }
    private static func track(_ e: MusicKit.MusicPlayer.Queue.Entry) async -> Track {
        if case .song(let s)? = e.item, s.previewAssets?.isEmpty == false { return Track(s) }
        var t = Track(id: e.id, title: e.title, who: e.subtitle ?? "", art: e.artwork?.url(width: 600, height: 600))
        if case .song(let s)? = e.item { t = Track(s) }
        // from somebody's own library: the shop knows more about it
        let own = MPMusicPlayerController.systemMusicPlayer.nowPlayingItem
        if let i = own {
            if t.who.isEmpty { t.who = i.artist ?? "" }
            t.seconds = i.playbackDuration
            if !i.playbackStoreID.isEmpty, i.playbackStoreID != "0" {
                let r = MusicCatalogResourceRequest<Song>(matching: \.id, equalTo: MusicItemID(i.playbackStoreID))
                if let s = try? await r.response().items.first { return Track(s) }
            }
        }
        return await found(t) ?? t
    }
    /// The same song in the catalogue: called the same, and as long.
    private static func found(_ t: Track) async -> Track? {
        guard !t.title.isEmpty else { return nil }
        var r = MusicCatalogSearchRequest(term: "\(t.title) \(t.who)", types: [Song.self])
        r.limit = 8
        guard let songs = try? await r.response().songs else { return nil }
        let plain = { (s: String) in s.lowercased().filter(\.isLetter) }
        return songs.first { plain($0.title) == plain(t.title) && (t.seconds == 0 || abs(($0.duration ?? 0) - t.seconds) < 4) }.map(Track.init)
    }

    // MARK: what the buttons do

    func play(_ s: Song, in list: [Song] = []) {
        stopFile()
        let at = list.firstIndex(of: s)
        next = at.map { Array(list[($0 + 1)...].prefix(3)) } ?? []
        // what's coming is shown at once, the player follows in a moment
        (from, track, playing, mark, entry) = (.music, Track(s), false, (0, CACurrentMediaTime()), nil)
        Task {
            do {
                if list.isEmpty { music.queue = [s] } else { music.queue = .init(for: list, startingAt: s) }
                try await music.play()
            } catch { trouble = Self.say(error) }
        }
    }
    /// A file of your own.
    func play(file: URL, title: String, who: String = "", genre: String = "") {
        do {
            try AVAudioSession.sharedInstance().setActive(true)
            let l = try AVAudioPlayer(contentsOf: file)
            if from == .music { music.pause() }
            local = l
            next = []
            l.play()
            (from, playing, mark) = (.file, true, (0, CACurrentMediaTime()))
            track = Track(id: "file:" + file.lastPathComponent, title: title, who: who, genre: genre, seconds: l.duration, file: file)
        } catch { trouble = "can't play that file" }
    }
    /// Something plays in the room, and somebody recognised it.
    func room(_ t: Track, at: Double) {
        if from == .music { music.pause() }
        stopFile()
        if track?.id != t.id { track = t }
        (from, playing, mark) = (.room, true, (at, CACurrentMediaTime()))
    }
    func quiet() {
        if from == .room { playing = false }
    }
    private func stopFile() {
        local?.stop()
        local = nil
    }
    func toggle() {
        switch from {
        case .file:
            guard let l = local else { return }
            if l.isPlaying { l.pause() } else { l.play() }
            playing = l.isPlaying
            mark = (l.currentTime, CACurrentMediaTime())
        case .room: playing.toggle()
        default:
            let on = playing
            mark = (time, CACurrentMediaTime())
            playing.toggle()
            Task {
                do { if on { music.pause() } else { try await music.play() } } catch {
                    playing = on
                    trouble = Self.say(error)
                }
            }
        }
    }
    func seek(_ t: Double) {
        mark = (t, CACurrentMediaTime())
        switch from {
        case .file: local?.currentTime = t
        case .music: music.playbackTime = t
        default: break
        }
    }
    func skip(_ by: Int) {
        guard from == .music else { return seek(0) }
        Task { do { if by > 0 { try await music.skipToNextEntry() } else if time > 4 { music.restartCurrentEntry() } else { try await music.skipToPreviousEntry() } } catch { trouble = Self.say(error) } }
    }
    private static func say(_ e: Error) -> String {
        "Apple Music can't play that right now."
    }
}

extension Track {
    init(_ s: Song) {
        self.init(id: s.id.rawValue, title: s.title, who: s.artistName, album: s.albumTitle ?? "", genre: s.genreNames.filter { $0 != "Music" }.joined(separator: ", "), seconds: s.duration ?? 0, art: s.artwork?.url(width: 600, height: 600), preview: s.previewAssets?.first?.url)
    }
}
