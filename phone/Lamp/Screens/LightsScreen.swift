import SwiftUI

/// Where your lamps are.
struct LightsScreen: View {
    @Environment(Home.self) private var home
    @State private var finding: Finding?

    var body: some View {
        NavigationStack {
            ScrollView {
                if home.bridge.key == nil {
                    Pairing().padding(.top, 30)
                } else {
                    VStack(alignment: .leading, spacing: 18) {
                        Board(finding: $finding).aspectRatio(1, contentMode: .fit)
                        if let f = finding {
                            VStack(alignment: .leading, spacing: 4) {
                                Text(f.strip ? "where on the strip is it glowing?" : "which one is glowing?").font(.hand(28))
                                Text("Tap it on the dice.").foregroundStyle(.secondary)
                            }
                            HStack {
                                Button("Skip") { next(f) }.buttonStyle(.glass)
                                Button("Stop") { end() }.buttonStyle(.glass)
                            }
                        } else {
                            Button("Find my lamps", systemImage: "scope") { Task { await begin() } }.buttonStyle(.glassProminent).controlSize(.large).foregroundStyle(Color.night)
                            if home.spots.contains(where: \.strip) {
                                HStack {
                                    Button("Turn the strip", systemImage: "rotate.right") { strip { ($0 + 0.25).truncatingRemainder(dividingBy: 1) } }
                                    Button("Flip it", systemImage: "arrow.left.arrow.right") { strip { (1.25 - $0).truncatingRemainder(dividingBy: 1) } }
                                }
                                .buttonStyle(.glass)
                            }
                            if home.bridge.areas.count > 1 {
                                Picker("Area", selection: Binding { home.bridge.area?.id ?? "" } set: { home.bridge.choose($0); home.place() }) { ForEach(home.bridge.areas) { Text("\($0.name), \($0.channels.count) lamps").tag($0.id) } }.pickerStyle(.navigationLink)
                            }
                            Menu("Bridge", systemImage: "ellipsis") {
                                Button("Look for new lamps", systemImage: "arrow.clockwise") { Task { await home.refresh() } }
                                Button("Make an area of all lamps", systemImage: "plus") { Task { do { try await home.bridge.make(Array(home.bridge.fixtures.prefix(10))); home.place() } catch { home.trouble = error.localizedDescription } } }
                                Button("Disconnect", systemImage: "xmark", role: .destructive) { Task { await home.lights(false); home.bridge.forget(); home.place() } }
                            }
                        }
                    }
                    .padding(20)
                }
            }
            .background(Color.night)
            .navigationTitle("Lights")
        }
        .onDisappear { if finding != nil { end() } }
        .onChange(of: home.bridge.state) { _, s in if s == .ready { home.place() } }
    }

    private func strip(_ f: (Double) -> Double) {
        home.put(home.spots.map { s in
            guard s.strip else { return s }
            let (x, y) = around(f(Double(CeilingView.Painter.along(s))))
            return Spot(id: s.id, x: x, y: y, strip: true)
        })
    }
    /// One lamp after the other glows, and you say which it is.
    private func begin() async {
        await home.lights(true)
        guard home.on else { return }
        let bulbs = home.spots.filter { !$0.strip }.map(\.id), belt = home.spots.filter(\.strip).map(\.id).sorted()
        // two pieces are enough to know where a strip starts and which way it runs
        let ends = belt.count > 3 ? [belt[0], belt[belt.count / 4]] : belt.prefix(1).map { $0 }
        finding = Finding(left: bulbs + ends, belt: belt, bulbs: bulbs.count)
        home.light.point(finding?.left.first)
    }
    private func next(_ f: Finding) {
        var f = f
        f.left.removeFirst()
        if f.left.isEmpty { return end() }
        finding = f
        home.light.point(f.left.first)
    }
    private func end() {
        finding = nil
        home.light.point(nil)
    }
}

struct Finding: Equatable {
    var left: [Int]
    var belt: [Int]
    var bulbs: Int
    /// where the first piece of the strip turned out to be
    var first: Double?
    var strip: Bool { left.first.map { belt.contains($0) } ?? false }
}

/// The box from below, with a dot for each lamp: drag them where they hang, or tap the one that glows.
private struct Board: View {
    @Environment(Home.self) private var home
    @Binding var finding: Finding?
    @State private var held: Int?

    private static let pips: [(Float, Float)] = [(-1, -1), (1, -1), (1, 1), (-1, 1), (0, 0)]
    var body: some View {
        GeometryReader { g in
            let w = g.size.width, box = w * 0.80
            let bulbs = home.spots.filter { !$0.strip }
            let wide = CGFloat(max(0.05, bulbs.map { max(abs($0.x), abs($0.y)) }.max() ?? 1))
            let at = { (s: Spot) -> CGPoint in
                s.strip ? CGPoint(x: w / 2 + CGFloat(s.x) * (box / 2 + 14), y: w / 2 + CGFloat(s.y) * (box / 2 + 14)) : CGPoint(x: w / 2 + CGFloat(s.x) / wide * box * 0.31, y: w / 2 + CGFloat(s.y) / wide * box * 0.31)
            }
            ZStack {
                CeilingGlow(light: home.light, spots: home.spots, at: at, box: box)
                if let f = finding {
                    if f.strip {
                        ForEach(0..<16, id: \.self) { i in
                            let k = (Double(i) + 0.5) / 16
                            let p = around(k)
                            Button { strip(f, k) } label: { Circle().fill(.white.opacity(0.16)).frame(width: 18, height: 18).frame(width: 40, height: 40).contentShape(.circle) }
                                .position(x: w / 2 + CGFloat(p.0) * (box / 2 + 14), y: w / 2 + CGFloat(p.1) * (box / 2 + 14)).accessibilityLabel("Place \(i + 1) of 16 around the box")
                        }
                    } else if f.bulbs <= 5 {
                        ForEach(0..<5, id: \.self) { i in
                            let p = Self.pips[i]
                            Button { bulb(f, p) } label: { Circle().strokeBorder(.white.opacity(0.5), lineWidth: 2).frame(width: 58, height: 58).frame(width: 84, height: 84).contentShape(.circle) }
                                .position(x: w / 2 + CGFloat(p.0) * box * 0.31, y: w / 2 + CGFloat(p.1) * box * 0.31).accessibilityLabel(["Far left", "Far right", "Near right", "Near left", "Middle"][i])
                        }
                    }
                }
            }
            .contentShape(.rect)
            .gesture(DragGesture(minimumDistance: finding == nil ? 2 : 0).onChanged { d in
                // tapping anywhere puts it there when it isn't a dice
                guard finding == nil else { return }
                if held == nil {
                    let far = { (s: Spot) -> CGFloat in hypot(at(s).x - d.startLocation.x, at(s).y - d.startLocation.y) }
                    held = bulbs.min { far($0) < far($1) }?.id
                    home.light.point(held)
                }
                guard let i = home.spots.firstIndex(where: { $0.id == held }) else { return }
                var s = home.spots
                let k = { (v: CGFloat) -> Float in Float(max(-1, min(1, (v - w / 2) / (box * 0.31)))) * Float(wide) }
                (s[i].x, s[i].y) = (k(d.location.x), k(d.location.y))
                home.put(s)
            }.onEnded { d in
                if let f = finding, !f.strip, f.bulbs > 5 {
                    let k = { (v: CGFloat) -> Float in Float(max(-1, min(1, (v - w / 2) / (box * 0.31)))) }
                    bulb(f, (k(d.location.x), k(d.location.y)))
                }
                held = nil
                if finding == nil { home.light.point(nil) }
            })
        }
        .sensoryFeedback(.impact(weight: .light), trigger: finding?.left.count)
    }
    private func bulb(_ f: Finding, _ p: (Float, Float)) {
        var s = home.spots
        guard let i = s.firstIndex(where: { $0.id == f.left.first }) else { return }
        // whoever was thought to be there goes where this one was
        if let o = s.firstIndex(where: { !$0.strip && $0.id != s[i].id && abs($0.x - p.0 * 0.5) < 0.15 && abs($0.y - p.1 * 0.5) < 0.15 }) { (s[o].x, s[o].y) = (s[i].x, s[i].y) }
        (s[i].x, s[i].y) = (p.0 * 0.5, p.1 * 0.5)
        home.put(s)
        go(f)
    }
    private func strip(_ f: Finding, _ k: Double) {
        var f = f
        if let a = f.first {
            // the second one says which way it runs
            let d = (k - a + 1.5).truncatingRemainder(dividingBy: 1) - 0.5
            lay(f.belt, a, d >= 0 ? 1 : -1)
        } else {
            f.first = k
            lay(f.belt, k, 1)
        }
        go(f)
    }
    private func lay(_ belt: [Int], _ from: Double, _ way: Double) {
        home.put(home.spots.map { s in
            guard let i = belt.firstIndex(of: s.id) else { return s }
            let (x, y) = around(from + way * Double(i) / Double(belt.count) + 2)
            return Spot(id: s.id, x: x, y: y, strip: true)
        })
    }
    private func go(_ f: Finding) {
        var f = f
        f.left.removeFirst()
        if f.left.isEmpty {
            finding = nil
            home.light.point(nil)
        } else {
            finding = f
            home.light.point(f.left.first)
        }
    }
}

/// The same lamps as flat dots, for setting them up.
private struct CeilingGlow: View {
    let light: Light
    let spots: [Spot]
    let at: (Spot) -> CGPoint
    let box: CGFloat
    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30)) { _ in
            Canvas { c, whole in
                // the glow of the strip reaches past the edges
                let size = CGSize(width: whole.width - 80, height: whole.height - 80)
                c.translateBy(x: 40, y: 40)
                var lit = [Float](repeating: 0, count: max(1, spots.count) * 4)
                _ = light.lit(&lit)
                let colour = { (i: Int) in Color(red: Double(lit[i * 4]), green: Double(lit[i * 4 + 1]), blue: Double(lit[i * 4 + 2])) }
                for i in spots.indices where spots[i].strip {
                    let p = at(spots[i]), r = box * 0.16
                    c.fill(Path(ellipseIn: CGRect(x: p.x - r, y: p.y - r, width: r * 2, height: r * 2)), with: .radialGradient(Gradient(colors: [colour(i).opacity(min(1, Double(lit[i * 4 + 3]) * 1.3)), .clear]), center: p, startRadius: 0, endRadius: r))
                }
                let b = CGRect(x: (size.width - box) / 2, y: (size.height - box) / 2, width: box, height: box)
                c.fill(Path(roundedRect: b, cornerRadius: 10), with: .color(Color(white: 0.105)))
                for i in spots.indices where !spots[i].strip {
                    let p = at(spots[i]), v = Double(lit[i * 4 + 3]), r: CGFloat = 19
                    c.fill(Path(ellipseIn: CGRect(x: p.x - r * 3, y: p.y - r * 3, width: r * 6, height: r * 6)), with: .radialGradient(Gradient(colors: [colour(i).opacity(v * 0.6), .clear]), center: p, startRadius: r * 0.7, endRadius: r * 3))
                    let dot = Path(ellipseIn: CGRect(x: p.x - r, y: p.y - r, width: r * 2, height: r * 2))
                    c.fill(dot, with: .color(Color(white: 0.2)))
                    c.fill(dot, with: .color(colour(i).opacity(min(1, v * 1.5))))
                }
            }
            .padding(-40)
        }
        .accessibilityHidden(true)
    }
}
