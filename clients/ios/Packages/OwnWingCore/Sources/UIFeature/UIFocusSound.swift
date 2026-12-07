import Foundation
import AVFoundation
import UICore

/// A live activity's focus sound (packages/contracts/ui/README.md § 2.2 `activity.sound`, revision 4): white, pink or brown
/// noise, or a soft tick each second, made here with no file (an `AVAudioSourceNode` on an `AVAudioEngine`), played
/// while the activity's timer runs. The audio session is `.playback` mixing with others (music keeps playing), and the
/// app's `audio` background mode keeps it going on the Lock Screen. One sound at a time, owned by one extension.
@MainActor public final class UIFocusSound {
    public static let shared = UIFocusSound()

    private var engine: AVAudioEngine?
    private let generator = UINoiseGenerator()
    /// what plays, and for which extension
    public private(set) var playing: (sound: UILiveSound, owner: String)?

    /// Starts (or changes) the sound; `volume` 0–1.
    public func play(_ sound: UILiveSound, volume: Double, owner: String) {
        generator.set(sound: sound, volume: Float(min(1, max(0, volume))))
        if playing != nil, engine?.isRunning == true {
            playing = (sound, owner)
            return
        }
        do {
            #if os(iOS)
            let session = AVAudioSession.sharedInstance()
            try session.setCategory(.playback, mode: .default, options: [.mixWithOthers])
            try session.setActive(true)
            #endif
            let engine = AVAudioEngine()
            let output = engine.outputNode.inputFormat(forBus: 0)
            let rate = output.sampleRate > 0 ? output.sampleRate : 48_000
            let format = AVAudioFormat(standardFormatWithSampleRate: rate, channels: 1)!
            generator.sampleRate = rate
            let g = generator
            let node = AVAudioSourceNode(format: format) { _, _, frames, buffers -> OSStatus in
                let list = UnsafeMutableAudioBufferListPointer(buffers)
                guard let data = list.first?.mData?.assumingMemoryBound(to: Float.self) else { return noErr }
                g.render(into: data, count: Int(frames))
                return noErr
            }
            engine.attach(node)
            engine.connect(node, to: engine.mainMixerNode, format: format)
            try engine.start()
            self.engine = engine
            playing = (sound, owner)
        } catch {
            uiLog.notice("focus sound: \(error.localizedDescription, privacy: .public)")
            stop()
        }
    }

    /// Stops it; with `owner`, only when that extension's sound plays.
    public func stop(owner: String? = nil) {
        if let owner, playing?.owner != owner { return }
        engine?.stop()
        engine = nil
        #if os(iOS)
        if playing != nil { try? AVAudioSession.sharedInstance().setActive(false, options: [.notifyOthersOnDeactivation]) }
        #endif
        playing = nil
    }
}

/// The samples, on the audio thread: a seeded xorshift for the noise (the same sound every time), Paul Kellet's filter
/// for pink, a leaky integrator for brown, and for the tick a 40 ms decaying 1.2 kHz blip on each whole second of
/// the stream. Its settings are plain words written by the main thread and read by the audio thread.
final class UINoiseGenerator: @unchecked Sendable {
    private var kind: Int32 = 0
    private var volume: Float = 0.5
    var sampleRate: Double = 48_000

    private var seed: UInt64 = 0x9E37_79B9_7F4A_7C15
    private var b0: Float = 0, b1: Float = 0, b2: Float = 0, b3: Float = 0, b4: Float = 0, b5: Float = 0, b6: Float = 0
    private var brown: Float = 0
    private var frame: Int = 0
    /// a gentle fade in, so starting never clicks
    private var fade: Float = 0

    func set(sound: UILiveSound, volume: Float) {
        switch sound {
        case .white: kind = 0
        case .pink: kind = 1
        case .brown: kind = 2
        case .tick: kind = 3
        }
        self.volume = volume
    }

    @inline(__always) private func white() -> Float {
        seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17
        return Float(Double(seed >> 11) / Double(1 << 53)) * 2 - 1
    }

    func render(into out: UnsafeMutablePointer<Float>, count: Int) {
        let k = kind, v = volume
        let period = max(1, Int(sampleRate))
        let tickLength = Int(sampleRate * 0.04)
        for i in 0..<count {
            var s: Float
            switch k {
            case 1:
                let w = white()
                b0 = 0.99886 * b0 + w * 0.0555179; b1 = 0.99332 * b1 + w * 0.0750759; b2 = 0.96900 * b2 + w * 0.1538520
                b3 = 0.86650 * b3 + w * 0.3104856; b4 = 0.55000 * b4 + w * 0.5329522; b5 = -0.7616 * b5 - w * 0.0168980
                s = (b0 + b1 + b2 + b3 + b4 + b5 + b6 + w * 0.5362) * 0.11
                b6 = w * 0.115926
            case 2:
                brown = (brown + 0.02 * white()) / 1.02
                s = brown * 3.5
            case 3:
                let at = frame % period
                if at < tickLength {
                    let t = Float(at) / Float(sampleRate)
                    s = sinf(2 * .pi * 1200 * t) * expf(-t * 90) * 0.6
                } else {
                    s = 0
                }
            default:
                s = white() * 0.5
            }
            if fade < 1 { fade = min(1, fade + 1 / Float(sampleRate * 0.8)) }
            out[i] = s * v * 0.6 * fade
            frame &+= 1
        }
    }
}
