import MusicKit
import SwiftUI
import UniformTypeIdentifiers

/// Your music, and everybody else's.
struct SongsScreen: View {
    /// something was picked
    let picked: () -> Void
    @Environment(Home.self) private var home
    @State private var words = ""
    @State private var hits: [Song] = []
    @State private var lists: [Playlist] = []
    @State private var recent: [Song] = []
    @State private var files = false

    var body: some View {
        NavigationStack {
            List { Group {
                if !words.isEmpty {
                    ForEach(hits) { s in SongRow(song: s) { home.player.play(s, in: hits); picked() } }
                } else {
                    if !home.player.allowed {
                        Section { Button("Connect Apple Music", systemImage: "music.note") { Task { await home.player.allow(); await load() } } }
                    }
                    if !recent.isEmpty { section("played lately") { ForEach(recent.prefix(6)) { s in SongRow(song: s) { home.player.play(s, in: recent); picked() } } } }
                    if !lists.isEmpty { section("your playlists") { ForEach(lists) { l in NavigationLink(value: l) { ListRow(list: l) } } } }
                    section("on this phone") {
                        Button("Play a file", systemImage: "folder") { files = true }
                        ForEach(["club", "slow"], id: \.self) { n in
                            Button("\(n.capitalized) demo", systemImage: "waveform") {
                                guard let u = Bundle.main.url(forResource: n, withExtension: "mp3") else { return }
                                home.player.play(file: u, title: "\(n) demo", who: "midnite", genre: n == "club" ? "Dance" : "R&B/Soul")
                                picked()
                            }
                        }
                    }
                }
            }.listRowBackground(Color.clear) }
            .listStyle(.plain)
            .scrollContentBackground(.hidden).background(Color.night)
            .navigationTitle("Songs")
            .navigationDestination(for: Playlist.self) { PlaylistScreen(list: $0, picked: picked) }
            .searchable(text: $words, prompt: "Songs on Apple Music")
            .task(id: words) { await search() }
            .task { await load() }
            .fileImporter(isPresented: $files, allowedContentTypes: [.audio]) { r in
                guard case .success(let u) = r else { return }
                // a copy of our own: the file may only be read for a moment
                let ok = u.startAccessingSecurityScopedResource()
                defer { if ok { u.stopAccessingSecurityScopedResource() } }
                let to = URL.temporaryDirectory.appendingPathComponent(u.lastPathComponent)
                try? FileManager.default.removeItem(at: to)
                guard (try? FileManager.default.copyItem(at: u, to: to)) != nil else { return }
                home.player.play(file: to, title: u.deletingPathExtension().lastPathComponent)
                picked()
            }
        }
    }
    private func section(_ name: String, @ViewBuilder _ rows: () -> some View) -> some View {
        Section { rows() } header: { Text(name).font(.hand(26, .title2)).foregroundStyle(Color.cream) }.listRowSeparator(.hidden)
    }
    private func load() async {
        guard home.player.allowed, lists.isEmpty else { return }
        var r = MusicRecentlyPlayedRequest<Song>()
        r.limit = 20
        if let s = try? await r.response().items { recent = Array(s) }
        var l = MusicLibraryRequest<Playlist>()
        l.sort(by: \.lastPlayedDate, ascending: false)
        if let p = try? await l.response().items { lists = Array(p) }
    }
    private func search() async {
        guard words.count > 1 else { return hits = [] }
        try? await Task.sleep(for: .milliseconds(280))
        guard !Task.isCancelled else { return }
        if !home.player.allowed { await home.player.allow() }
        var r = MusicCatalogSearchRequest(term: words, types: [Song.self])
        r.limit = 25
        if let s = try? await r.response().songs, !Task.isCancelled { hits = Array(s) }
    }
}
struct SongRow: View {
    let song: Song
    let play: () -> Void
    var body: some View {
        Button(action: play) {
            HStack(spacing: 12) {
                if let a = song.artwork { ArtworkImage(a, width: 48).clipShape(.rect(cornerRadius: 8, style: .continuous)) } else { RoundedRectangle(cornerRadius: 8).fill(.white.opacity(0.08)).frame(width: 48, height: 48) }
                VStack(alignment: .leading) {
                    Text(song.title).lineLimit(1)
                    Text(song.artistName).font(.subheadline).foregroundStyle(.secondary).lineLimit(1)
                }
            }
        }
        .listRowSeparator(.hidden)
    }
}
private struct ListRow: View {
    let list: Playlist
    var body: some View {
        HStack(spacing: 12) {
            if let a = list.artwork { ArtworkImage(a, width: 48).clipShape(.rect(cornerRadius: 8, style: .continuous)) } else { RoundedRectangle(cornerRadius: 8).fill(.white.opacity(0.08)).frame(width: 48, height: 48).overlay { Image(systemName: "music.note").foregroundStyle(.secondary) } }
            Text(list.name).lineLimit(1)
        }
    }
}
struct PlaylistScreen: View {
    let list: Playlist
    let picked: () -> Void
    @Environment(Home.self) private var home
    @State private var songs: [Song]?
    var body: some View {
        List(songs ?? []) { s in SongRow(song: s) { home.player.play(s, in: songs ?? []); picked() }.listRowBackground(Color.clear) }
            .listStyle(.plain).scrollContentBackground(.hidden).background(Color.night).navigationTitle(list.name)
            .overlay { if songs == nil { ProgressView() } else if songs?.isEmpty == true { ContentUnavailableView("No songs", systemImage: "music.note") } }
            .task {
                let t = try? await list.with([.tracks]).tracks
                songs = t?.compactMap { if case .song(let s) = $0 { s } else { nil } } ?? []
            }
    }
}
