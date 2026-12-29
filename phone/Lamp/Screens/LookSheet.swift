import SwiftUI

/// How the show looks. The ceiling behind it changes while you do.
struct LookSheet: View {
    @Environment(Home.self) private var home
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        @Bindable var home = home
        NavigationStack {
            Form {
                Section {
                    row("Brightest", $home.look.bright, 0.15...1)
                    row("Dark in between", $home.look.dark, 0...1)
                    row("How long hits glow", $home.look.fade, 0...1)
                }
                Section {
                    ScrollView(.horizontal) {
                        LazyHGrid(rows: [.init(.fixed(44)), .init(.fixed(44)), .init(.fixed(44))], spacing: 8) {
                            ForEach(Look.moves, id: \.self) { m in
                                let on = home.look.only == m
                                Button { home.look.only = m } label: {
                                    Text(m.isEmpty ? "auto" : m).font(.hand(20, .body)).frame(minWidth: 66).padding(.horizontal, 10).frame(height: 42)
                                        .foregroundStyle(on ? Color.night : .cream)
                                        .background(on ? AnyShapeStyle(Color.cream) : AnyShapeStyle(.white.opacity(0.08)), in: .rect(cornerRadius: 12, style: .continuous))
                                }
                                .buttonStyle(.plain).accessibilityAddTraits(on ? .isSelected : [])
                            }
                        }
                        .padding(.vertical, 8).padding(.horizontal, 16)
                    }
                    .scrollIndicators(.hidden).listRowInsets(.init())
                    .sensoryFeedback(.selection, trigger: home.look.only)
                } header: { Text("animations").font(.hand(24, .title2)).textCase(nil).foregroundStyle(Color.cream) }
                Section {
                    Toggle("Colours from the cover", isOn: Binding { home.look.colours.isEmpty } set: { home.look.colours = $0 ? [] : Array((home.learn.facts.colours + [0xff1a8c, 0x18c8ff, 0x8a2bff]).prefix(3)) })
                    if !home.look.colours.isEmpty {
                        HStack { ForEach(home.look.colours.indices, id: \.self) { i in
                            ColorPicker("Colour \(i + 1)", selection: Binding { Color(home.look.colours[i]) } set: { home.look.colours[i] = $0.hex }, supportsOpacity: false).labelsHidden().frame(maxWidth: .infinity)
                        } }
                    }
                    Toggle("Words change the lights", isOn: $home.look.words)
                } footer: { Text("When someone sings “red”, “fire” or “lights off”, the lamps do it.") }
                Section {
                    VStack(alignment: .leading) {
                        HStack { Text("Timing"); Spacer(); Text(home.early == 0 ? "together" : "\(abs(Int((home.early * 1000).rounded()))) ms \(home.early > 0 ? "sooner" : "later")").foregroundStyle(.secondary).monospacedDigit() }
                        Slider(value: $home.early, in: -2...0.4, step: 0.01) { Text("Timing") }
                    }
                } footer: { Text("AirPlay and Bluetooth speakers play late. Slide left until the lamps hit on the beat.") }
            }
            .navigationTitle("Look").navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done", systemImage: "checkmark") { dismiss() } } }
        }
    }
    private func row(_ name: String, _ v: Binding<Float>, _ r: ClosedRange<Float>) -> some View {
        VStack(alignment: .leading, spacing: 2) { Text(name); Slider(value: v, in: r) { Text(name) } }
    }
}
extension Color {
    var hex: UInt32 {
        let c = resolve(in: EnvironmentValues())
        return [c.red, c.green, c.blue].reduce(0) { $0 << 8 | UInt32(max(0, min(255, $1 * 255))) }
    }
}
