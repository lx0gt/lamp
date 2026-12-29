import SwiftUI

@main
struct LampApp: App {
    @State private var home = Home()
    var body: some Scene {
        WindowGroup {
            Root().environment(home).preferredColorScheme(.dark).tint(.cream)
        }
    }
}

extension Color {
    static let cream = Color(red: 0.937, green: 0.906, blue: 0.863)
    static let night = Color(red: 0.039, green: 0.035, blue: 0.043)
    init(_ c: UInt32) { self.init(red: Double(c >> 16 & 255) / 255, green: Double(c >> 8 & 255) / 255, blue: Double(c & 255) / 255) }
}
extension Font {
    /// lamp writes its headings by hand
    static func hand(_ size: CGFloat, _ like: Font.TextStyle = .title) -> Font { .custom("GochiHand-Regular", size: size, relativeTo: like) }
}

struct Root: View {
    enum Page: String { case now, songs, lights }
    @Environment(Home.self) private var home
    @State private var page = Page(rawValue: UserDefaults.standard.string(forKey: "tab") ?? "") ?? .now
    @AppStorage("welcomed") private var welcomed = false
    @State private var welcome = false

    var body: some View {
        TabView(selection: $page) {
            Tab("Now", systemImage: "lightbulb.fill", value: .now) { NowScreen() }
            Tab("Songs", systemImage: "music.note.list", value: .songs) { SongsScreen { page = .now } }
            Tab("Lights", systemImage: "die.face.5.fill", value: .lights) { LightsScreen() }
        }
        .tabViewBottomAccessory(isEnabled: page != .now && home.player.track != nil) { Strip().onTapGesture { page = .now } }
        .sheet(isPresented: $welcome, onDismiss: { welcomed = true }) { Welcome() }
        .alert(home.trouble ?? home.player.trouble ?? "", isPresented: Binding { home.trouble != nil || home.player.trouble != nil } set: { if !$0 { (home.trouble, home.player.trouble) = (nil, nil) } }) { Button("OK") {} }
        .task { if !(await Tryout.run(home)) { welcome = !welcomed } }
    }
}

/// What's playing, above the tabs.
struct Strip: View {
    @Environment(Home.self) private var home
    var body: some View {
        HStack(spacing: 12) {
            Dice(light: home.light, spots: home.spots).frame(width: 30, height: 30)
            VStack(alignment: .leading, spacing: 0) {
                Text(home.player.track?.title ?? "").font(.subheadline.weight(.semibold)).lineLimit(1)
                Text(home.player.track?.who ?? "").font(.caption).foregroundStyle(.secondary).lineLimit(1)
            }
            Spacer(minLength: 0)
            Button { home.player.toggle() } label: { Image(systemName: home.player.playing ? "pause.fill" : "play.fill").font(.title3).frame(width: 44, height: 44) }
                .accessibilityLabel(home.player.playing ? "Pause" : "Play")
        }
        .padding(.horizontal, 14)
        .contentShape(.rect)
    }
}

/// The lamps, small, as dots.
struct Dice: View {
    let light: Light
    let spots: [Spot]
    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30)) { _ in
            Canvas { c, size in
                var lit = [Float](repeating: 0, count: max(1, spots.count) * 4)
                _ = light.lit(&lit)
                let r = size.width * 0.12
                c.fill(Path(roundedRect: CGRect(origin: .zero, size: size), cornerRadius: size.width * 0.24), with: .color(.white.opacity(0.08)))
                let on = spots.indices.filter { !spots[$0].strip }
                let wide = max(0.05, on.map { max(abs(spots[$0].x), abs(spots[$0].y)) }.max() ?? 1)
                for i in on {
                    let p = CGPoint(x: size.width * (0.5 + 0.27 * CGFloat(spots[i].x / wide)), y: size.height * (0.5 + 0.27 * CGFloat(spots[i].y / wide)))
                    let v = Double(lit[i * 4 + 3])
                    let dot = Path(ellipseIn: CGRect(x: p.x - r, y: p.y - r, width: r * 2, height: r * 2))
                    c.fill(dot, with: .color(.white.opacity(0.14)))
                    c.fill(dot, with: .color(Color(red: Double(lit[i * 4]), green: Double(lit[i * 4 + 1]), blue: Double(lit[i * 4 + 2])).opacity(min(1, v * 1.5))))
                }
            }
        }
        .accessibilityHidden(true)
    }
}

/// For trying it out on a computer: `-demo club -bridge 127.0.0.1:8443:2100 -on YES -tab lights`.
enum Tryout {
    @MainActor static func run(_ home: Home) async -> Bool {
        let d = UserDefaults.standard, a = ProcessInfo.processInfo.arguments
        guard a.contains("-demo") || a.contains("-bridge") else { return false }
        setvbuf(stdout, nil, _IOLBF, 0)
        if let b = d.string(forKey: "bridge") {
            home.bridge.pair(ip: b)
            for _ in 0..<100 where home.bridge.state != .ready { try? await Task.sleep(for: .milliseconds(100)) }
            print("LAMP bridge \(home.bridge.state) \(home.bridge.fixtures.count) lights, \(home.bridge.areas.map { "\($0.name) \($0.channels.count)" })")
            home.place()
        }
        if let n = d.string(forKey: "demo"), let u = Bundle.main.url(forResource: n, withExtension: "mp3") {
            home.player.play(file: u, title: n + " demo", who: "midnite", genre: n == "club" ? "Dance" : "R&B/Soul")
            if d.double(forKey: "at") > 0 { home.player.seek(d.double(forKey: "at")) }
        }
        if a.contains("-on") {
            await home.lights(true)
            try? await Task.sleep(for: .seconds(1.5))
        }
        let f = home.learn.facts
        print("LAMP line \(home.light.line) on \(home.on) bpm \(f.bpm) \(f.name) drops \(f.drops.map(\.at)) sure \(f.sure) \(home.trouble ?? "")")
        return true
    }
}
