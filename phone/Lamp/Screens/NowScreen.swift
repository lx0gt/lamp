import SwiftUI

/// The song and the ceiling it lights.
struct NowScreen: View {
    @Environment(Home.self) private var home
    @State private var look = UserDefaults.standard.bool(forKey: "looksheet")

    var body: some View {
        @Bindable var home = home
        ZStack(alignment: .bottom) {
            CeilingView(light: home.light, spots: home.spots, zoom: 0.95, lift: [0, look ? -0.52 : -0.36]).ignoresSafeArea()
            // down to the very edge, behind the tabs too
            VStack(spacing: 0) {
                Spacer(minLength: 0)
                LinearGradient(stops: [.init(color: .night.opacity(0), location: 0), .init(color: .night.opacity(0.85), location: 0.38), .init(color: .night, location: 0.8)], startPoint: .top, endPoint: .bottom).frame(height: 520)
            }
            .ignoresSafeArea().allowsHitTesting(false)
            VStack(alignment: .leading, spacing: 0) {
                if let t = home.player.track {
                    Text(t.title).font(.hand(36, .largeTitle)).lineLimit(2).minimumScaleFactor(0.7)
                    HStack(alignment: .firstTextBaseline) {
                        Text(t.who).lineLimit(1)
                        Spacer(minLength: 12)
                        if home.learn.facts.bpm > 0, home.learn.facts.key == t.id { Text("\(Int(home.learn.facts.bpm.rounded())) bpm, \(home.learn.facts.name)").lineLimit(1).layoutPriority(1) }
                    }
                    .font(.subheadline).foregroundStyle(.secondary)
                    SongMap().frame(height: 46).padding(.top, 16)
                    Buttons().padding(.top, 10)
                } else {
                    Text("pick a song").font(.hand(36, .largeTitle))
                    Text("Play something here or in the Music app.").font(.subheadline).foregroundStyle(.secondary).padding(.bottom, 24)
                }
                Lamps(look: $look).padding(.top, 14)
            }
            .padding(.horizontal, 22).padding(.bottom, 14)
            // only the ceiling is left to see behind the sheet
            .opacity(look ? 0 : 1).animation(.easeOut(duration: 0.2), value: look)
        }
        .background(Color.night)
        .sheet(isPresented: $look) { LookSheet().presentationDetents([.medium, .large]).presentationBackgroundInteraction(.enabled(upThrough: .medium)) }
    }
}

/// Every part of the song as a block, as tall as it is big; a diamond where it drops. Drag to go somewhere.
struct SongMap: View {
    @Environment(Home.self) private var home
    @State private var drag: Double?

    var body: some View {
        let f = home.learn.facts
        let long = max(1, home.player.track?.seconds ?? 0, f.parts.last?.to ?? 0)
        GeometryReader { g in
            TimelineView(.animation(minimumInterval: 0.1, paused: !home.player.playing && drag == nil)) { _ in
                blocks(f, drag ?? home.player.time, long, g.size)
            }
            .contentShape(.rect)
            .gesture(DragGesture(minimumDistance: 0).onChanged { drag = long * max(0, min(0.995, $0.location.x / g.size.width)) }.onEnded { _ in
                if let d = drag { home.player.seek(d) }
                drag = nil
            })
        }
        .accessibilityElement()
        .accessibilityLabel("Where in the song")
        .accessibilityValue("\(Int(home.player.time)) of \(Int(long)) seconds")
        .accessibilityAdjustableAction { home.player.seek(max(0, min(long - 1, home.player.time + ($0 == .increment ? 10 : -10)))) }
        .sensoryFeedback(.selection, trigger: drag.map { d in f.parts.firstIndex { d < $0.to } ?? 0 })
    }

    private func blocks(_ f: Facts, _ t: Double, _ long: Double, _ size: CGSize) -> some View {
        let lit = Color(f.colours.first ?? 0xefe7dc)
        let drops: [Double] = f.drops.filter { $0.power > 0.4 }.map(\.at)
        let tall: CGFloat = size.height
        let wide: (Double) -> CGFloat = { size.width * CGFloat($0 / long) }
        return ZStack(alignment: .bottomLeading) {
            ForEach(Array(f.parts.enumerated()), id: \.offset) { _, p in
                let on: Bool = t >= p.from && t < p.to
                RoundedRectangle(cornerRadius: 4, style: .continuous)
                    .fill(on ? lit : Color.white.opacity(0.17))
                    .frame(width: max(2, wide(p.to - p.from) - 2), height: 7 + (tall - 15) * CGFloat(p.size))
                    .offset(x: wide(p.from))
            }
            ForEach(drops, id: \.self) { d in
                Rectangle().fill(Color.cream).frame(width: 5, height: 5).rotationEffect(.degrees(45)).offset(x: wide(d) - 2.5, y: 5 - tall)
            }
            Capsule().fill(Color.cream).frame(width: 2.5, height: tall).offset(x: min(size.width, wide(t)) - 1)
        }
        .frame(width: size.width, height: tall, alignment: .bottomLeading)
    }
}

private struct Buttons: View {
    @Environment(Home.self) private var home
    var body: some View {
        HStack {
            Spacer()
            Button { home.player.skip(-1) } label: { Image(systemName: "backward.fill").font(.title2).frame(width: 60, height: 60) }.accessibilityLabel("Back")
            Spacer()
            Button { home.player.toggle() } label: { Image(systemName: home.player.playing ? "pause.fill" : "play.fill").font(.system(size: 40)).contentTransition(.symbolEffect(.replace)).frame(width: 72, height: 64) }
                .accessibilityLabel(home.player.playing ? "Pause" : "Play")
            Spacer()
            Button { home.player.skip(1) } label: { Image(systemName: "forward.fill").font(.title2).frame(width: 60, height: 60) }.accessibilityLabel("Next")
            Spacer()
        }
        .foregroundStyle(Color.cream)
        .sensoryFeedback(.impact(weight: .light), trigger: home.player.playing)
    }
}

/// The lamps: on or off, how bright, and the rest of it.
private struct Lamps: View {
    @Environment(Home.self) private var home
    @Binding var look: Bool
    @State private var pair = false

    var body: some View {
        @Bindable var home = home
        GlassEffectContainer(spacing: 10) {
            HStack(spacing: 10) {
                Button {
                    if home.bridge.key == nil { pair = true } else { Task { await home.lights(!home.on) } }
                } label: {
                    Image(systemName: home.on ? "lightbulb.max.fill" : "lightbulb.slash").font(.title3).contentTransition(.symbolEffect(.replace)).symbolEffect(.pulse, isActive: home.opening).frame(width: 30, height: 34)
                }
                .buttonStyle(.glass(home.on ? .regular.tint(Color(home.learn.facts.colours.first ?? 0xffa030).opacity(0.75)) : .regular))
                .accessibilityLabel(home.on ? "Turn the show off" : "Turn the show on")
                Slider(value: $home.look.bright, in: 0.15...1) { Text("Brightest") } minimumValueLabel: { Image(systemName: "sun.min.fill") } maximumValueLabel: { Image(systemName: "sun.max.fill") }
                    .foregroundStyle(.secondary).padding(.horizontal, 14).frame(height: 48).glassEffect()
                Button { Task { await home.listen(!home.ears.on) } } label: { Image(systemName: home.ears.on ? "ear.fill" : "ear").font(.title3).frame(width: 26, height: 34) }
                    .buttonStyle(.glass(home.ears.on ? .regular.tint(Color.cream.opacity(0.4)) : .regular))
                    .accessibilityLabel(home.ears.on ? "Stop listening to the room" : "Listen to the room")
                Button { look.toggle() } label: { Image(systemName: "slider.horizontal.3").font(.title3).frame(width: 26, height: 34) }
                    .buttonStyle(.glass).accessibilityLabel("How it looks")
            }
        }
        .sensoryFeedback(.impact, trigger: home.on)
        .sheet(isPresented: $pair) { NavigationStack { Pairing().toolbar { ToolbarItem(placement: .cancellationAction) { Button("Close", systemImage: "xmark") { pair = false } } } }.presentationDetents([.medium]) }
        .onChange(of: home.bridge.state) { _, s in
            guard pair, s == .ready else { return }
            pair = false
            home.place()
            Task { await home.lights(true) }
        }
    }
}
