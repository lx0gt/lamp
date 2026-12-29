// What Apple's Music Understanding makes of a file, as the JSON the light engine takes (`song::Heard`). For the Mac.
import AVFoundation
import MusicUnderstanding
let u = URL(fileURLWithPath: CommandLine.arguments[1])
let asset = AVURLAsset(url: u, options: [AVURLAssetPreferPreciseDurationAndTimingKey: true])
let t = Date()
let s = try await MusicUnderstandingSession(asset: asset)
let r = try await s.analyze()
var o: [String: Any] = ["from": 0, "seconds": try await asset.load(.duration).seconds]
if let y = r.rhythm { o["bpm"] = y.beatsPerMinute; o["beats"] = y.beats.map(\.seconds); o["bars"] = y.bars.map(\.seconds) }
o["sections"] = r.structure?.sections.map { [$0.start.seconds, $0.end.seconds] } ?? []
o["pace"] = r.pace?.ranges.map { [$0.range.start.seconds, $0.range.end.seconds, $0.value] } ?? []
if let k = r.key?.ranges.first { o["minor"] = k.value.mode == .minor }
for (i, v) in r.instrumentActivity?.ranges ?? [:] { print("//", i.rawValue, v.map { "\(Int($0.start.seconds))-\(Int($0.end.seconds))" }.joined(separator: " ")) }
print("// took", Date().timeIntervalSince(t))
print(String(data: try JSONSerialization.data(withJSONObject: o), encoding: .utf8)!)
