import MetalKit
import SwiftUI

/// Your ceiling, as the lamps are lighting it this moment.
struct CeilingView: UIViewRepresentable {
    let light: Light
    let spots: [Spot]
    /// bigger is closer
    var zoom: Float = 0.98
    /// the picture's middle, moved by this much of its width
    var lift = SIMD2<Float>(0, 0)

    func makeCoordinator() -> Painter { Painter(light) }
    func makeUIView(context: Context) -> MTKView {
        let v = MTKView(frame: .zero, device: MTLCreateSystemDefaultDevice())
        v.delegate = context.coordinator
        v.colorPixelFormat = .bgra8Unorm
        v.preferredFramesPerSecond = 60
        v.isOpaque = true
        // soft light doesn't need every pixel
        v.autoResizeDrawable = false
        v.isUserInteractionEnabled = false
        v.isAccessibilityElement = false
        context.coordinator.start(v)
        return v
    }
    func updateUIView(_ v: MTKView, context: Context) {
        context.coordinator.set(spots, zoom: zoom, lift: lift)
    }

    final class Painter: NSObject, MTKViewDelegate {
        /// laid out like `Room` in Ceiling.metal
        struct Room {
            var size = SIMD2<Float>(1, 1)
            var t: Float = 0
            var spots: Int32 = 0
            var strips: Int32 = 0
            var zoom: Float = 1
            var lift = SIMD2<Float>(0, 0)
        }
        private let light: Light
        private var queue: MTLCommandQueue?
        private var pipe: MTLRenderPipelineState?
        private var room = Room()
        private var at = [SIMD4<Float>](repeating: .zero, count: 12)
        /// where each lamp's colour goes: a spot, or a place on the strip
        private var bulbs: [Int] = []
        private var belt: [Int] = []
        private var lit = [Float](repeating: 0, count: 32 * 4)
        private let from = CACurrentMediaTime()

        init(_ l: Light) { light = l }
        func start(_ v: MTKView) {
            guard let d = v.device, let lib = d.makeDefaultLibrary() else { return }
            queue = d.makeCommandQueue()
            let p = MTLRenderPipelineDescriptor()
            p.vertexFunction = lib.makeFunction(name: "ceiling_v")
            p.fragmentFunction = lib.makeFunction(name: "ceiling_f")
            p.colorAttachments[0].pixelFormat = v.colorPixelFormat
            pipe = try? d.makeRenderPipelineState(descriptor: p)
        }
        func set(_ s: [Spot], zoom: Float, lift: SIMD2<Float>) {
            (room.zoom, room.lift) = (zoom, lift)
            let b = s.indices.filter { !s[$0].strip }
            let n = s.indices.filter { s[$0].strip }
            bulbs = Array(b.prefix(12))
            // clockwise from the far left corner, the way the picture has it
            belt = Array(n.sorted { Self.along(s[$0]) < Self.along(s[$1]) }.prefix(24))
            let (x, y) = (bulbs.map { s[$0].x }, bulbs.map { s[$0].y })
            let (cx, cy) = (((x.min() ?? 0) + (x.max() ?? 0)) / 2, ((y.min() ?? 0) + (y.max() ?? 0)) / 2)
            let w = max((x.max() ?? 0) - cx, (y.max() ?? 0) - cy, 0.05)
            for (i, k) in bulbs.enumerated() { at[i] = [(s[k].x - cx) / w, (s[k].y - cy) / w, 0, 0] }
        }
        static func along(_ s: Spot) -> Float {
            let (a, b) = (abs(s.x) + 1e-5, abs(s.y) + 1e-5)
            if b > a { return s.y < 0 ? (s.x / b + 1) / 8 : 0.5 + (1 - s.x / b) / 8 }
            return s.x > 0 ? 0.25 + (s.y / a + 1) / 8 : 0.75 + (1 - s.y / a) / 8
        }
        func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {}
        func draw(in v: MTKView) {
            let want = CGSize(width: (v.bounds.width * 1.5).rounded(), height: (v.bounds.height * 1.5).rounded())
            if v.drawableSize != want, want.width > 1, want.height > 1 { v.drawableSize = want }
            guard let pipe, let c = queue?.makeCommandBuffer(), let p = v.currentRenderPassDescriptor, let e = c.makeRenderCommandEncoder(descriptor: p) else { return }
            _ = light.lit(&lit)
            let one = { (i: Int) -> SIMD4<Float> in i * 4 + 3 < self.lit.count ? [self.lit[i * 4], self.lit[i * 4 + 1], self.lit[i * 4 + 2], self.lit[i * 4 + 3]] : .zero }
            var colours = [SIMD4<Float>](repeating: .zero, count: 12), band = [SIMD4<Float>](repeating: .zero, count: 24)
            for (i, k) in bulbs.enumerated() { colours[i] = one(k) }
            for (i, k) in belt.enumerated() { band[i] = one(k) }
            room.size = [Float(v.drawableSize.width), Float(v.drawableSize.height)]
            room.t = Float((CACurrentMediaTime() - from).truncatingRemainder(dividingBy: 1000))
            (room.spots, room.strips) = (Int32(bulbs.count), Int32(belt.count))
            var bytes = Data()
            withUnsafeBytes(of: &room) { bytes.append(contentsOf: $0) }
            // the lists start on a multiple of sixteen
            bytes.append(Data(count: (16 - bytes.count % 16) % 16))
            for l in [at, colours, band] { l.withUnsafeBytes { bytes.append(contentsOf: $0) } }
            bytes.withUnsafeBytes { e.setFragmentBytes($0.baseAddress!, length: bytes.count, index: 0) }
            e.setRenderPipelineState(pipe)
            e.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
            e.endEncoding()
            if let d = v.currentDrawable { c.present(d) }
            c.commit()
        }
    }
}
