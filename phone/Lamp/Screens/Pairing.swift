import SwiftUI

/// Finding the bridge and getting its key: one press of its button.
struct Pairing: View {
    @Environment(Home.self) private var home
    @State private var ip = ""
    @State private var typing = false

    var body: some View {
        VStack(spacing: 18) {
            button
            Text(title).font(.hand(32)).multilineTextAlignment(.center)
            switch home.bridge.state {
            case .none: Button("Find my bridge") { home.bridge.pair() }.buttonStyle(.glassProminent).controlSize(.large).foregroundStyle(Color.night)
            case .looking: ProgressView()
            case .press: Button("Cancel") { home.bridge.stop() }.buttonStyle(.glass)
            case .trouble:
                Button("Try again") { home.bridge.pair() }.buttonStyle(.glassProminent).foregroundStyle(Color.night)
                Button("Type its address") { typing = true }.buttonStyle(.glass)
            case .ready: EmptyView()
            }
        }
        .frame(maxWidth: .infinity).padding(24)
        .alert("Address", isPresented: $typing) {
            TextField("192.168.1.20", text: $ip).keyboardType(.numbersAndPunctuation)
            Button("Connect") { home.bridge.pair(ip: ip) }
            Button("Cancel", role: .cancel) {}
        } message: { Text("It's in the Hue app under the bridge's settings.") }
    }
    private var title: String {
        switch home.bridge.state {
        case .none: "connect your Hue bridge"
        case .looking: "looking for it"
        case .press: "press the round button on it"
        case .ready: "connected"
        case .trouble(let s): s
        }
    }
    /// the bridge from above, its ring waiting to be pressed
    private var button: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 26, style: .continuous).fill(LinearGradient(colors: [Color(white: 0.22), Color(white: 0.13)], startPoint: .top, endPoint: .bottom)).frame(width: 116, height: 116)
            Circle().strokeBorder(Color(white: 0.34), lineWidth: 2).frame(width: 52, height: 52)
            PhaseAnimator([0.25, 1.0], trigger: home.bridge.state) { _ in
                Circle().fill(Color.cream).frame(width: 40, height: 40).opacity(home.bridge.state == .press ? 1 : 0.18)
            }
            .phaseAnimator([1.0, 0.35]) { v, p in v.opacity(home.bridge.state == .press ? p : 1) } animation: { _ in .easeInOut(duration: 0.7) }
        }
        .accessibilityHidden(true)
    }
}

/// The first time: music, then the lamps.
struct Welcome: View {
    @Environment(Home.self) private var home
    @Environment(\.dismiss) private var dismiss
    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                CeilingView(light: home.light, spots: home.spots, zoom: 1.0, lift: [0, 0]).frame(height: 300).clipShape(.rect(cornerRadius: 28, style: .continuous)).padding(.horizontal, 20)
                if !home.player.allowed {
                    VStack(spacing: 18) {
                        Text("your ceiling, dancing").font(.hand(36, .largeTitle)).multilineTextAlignment(.center)
                        Button("Connect Apple Music") { Task { await home.player.allow() } }.buttonStyle(.glassProminent).controlSize(.large).foregroundStyle(Color.night)
                    }
                    .padding(.top, 34)
                } else if home.bridge.state != .ready {
                    Pairing()
                } else {
                    VStack(spacing: 18) {
                        Text("ready").font(.hand(36, .largeTitle))
                        Text("Find my lamps, under Lights, puts each one where it hangs.").foregroundStyle(.secondary).multilineTextAlignment(.center)
                        Button("Start") { home.place(); dismiss() }.buttonStyle(.glassProminent).controlSize(.large).foregroundStyle(Color.night)
                    }
                    .padding(34)
                }
                Spacer()
            }
            .padding(.top, 8)
            .background(Color.night)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Later") { dismiss() } } }
        }
        .onAppear { home.light.clock(60, playing: true) }
    }
}
