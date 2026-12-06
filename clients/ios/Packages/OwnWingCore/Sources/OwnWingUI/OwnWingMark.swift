import SwiftUI

/// OwnWing's mark, from the owner's drawing (docs/brand/ownwing-source.svg): a cloud whose arch is a
/// padlock's shackle, a folder with its keyhole cut out, and a wing. White and pale blue on the
/// Apple-blue tile, drawn natively from the same paths (generated onto the 120-unit grid;
/// docs/brand/README.md). `plain` drops the tile (the glyph alone, on a dark or blue ground).
public struct OwnWingMark: View {
    var size: CGFloat = 56
    var plain = false
    public init(size: CGFloat = 56, plain: Bool = false) { self.size = size; self.plain = plain }
    /// the tile's blue, top to bottom
    public static let blueTop = Color(hex: 0x4A94FF)
    public static let blueBottom = Color(hex: 0x1060F0)
    public static let glyph = Color.white
    public static let wingTint = Color(hex: 0xCFE2FF)

    public var body: some View {
        let k = size / 120
        ZStack {
            if !plain {
                RoundedRectangle(cornerRadius: 28 * k, style: .continuous)
                    .fill(LinearGradient(colors: [Self.blueTop, Self.blueBottom], startPoint: .top, endPoint: .bottom))
            }
            Self.cloud(k).fill(Self.glyph, style: FillStyle(eoFill: true))
            Self.wing(k).fill(Self.wingTint, style: FillStyle(eoFill: true))
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }

    // Generated from docs/brand/ownwing-source.svg (scaled onto the 120-unit grid, 84 wide, centred).
    nonisolated static func cloud(_ k: CGFloat) -> Path {
        let pt = { (x: CGFloat, y: CGFloat) in CGPoint(x: x * k, y: y * k) }
        var p = Path()
        p.move(to: pt(36.705, 87.437))
        p.addCurve(to: pt(33.187, 86.781), control1: pt(35.008, 87.205), control2: pt(34.372, 87.086))
        p.addCurve(to: pt(18.234, 71.33), control1: pt(25.578, 84.823), control2: pt(19.892, 78.948))
        p.addCurve(to: pt(18.234, 64.761), control1: pt(17.922, 69.898), control2: pt(17.922, 66.192))
        p.addCurve(to: pt(29.216, 50.684), control1: pt(19.527, 58.826), control2: pt(23.572, 53.641))
        p.addCurve(to: pt(36.304, 48.331), control1: pt(31.409, 49.535), control2: pt(32.993, 49.009))
        p.addCurve(to: pt(39.118, 45.788), control1: pt(37.57, 48.071), control2: pt(38.552, 47.185))
        p.addCurve(to: pt(47.932, 35.361), control1: pt(40.809, 41.629), control2: pt(44.09, 37.746))
        p.addCurve(to: pt(68.587, 34.062), control1: pt(54.196, 31.469), control2: pt(61.924, 30.982))
        p.addCurve(to: pt(78.251, 42.647), control1: pt(72.387, 35.816), control2: pt(76.026, 39.05))
        p.addCurve(to: pt(80.78, 48.579), control1: pt(79.657, 44.919), control2: pt(80.776, 47.546))
        p.addCurve(to: pt(79.629, 50.643), control1: pt(80.782, 49.453), control2: pt(80.348, 50.233))
        p.addCurve(to: pt(75.702, 52.545), control1: pt(76.252, 52.569), control2: pt(76.302, 52.545))
        p.addCurve(to: pt(74.592, 52.237), control1: pt(75.291, 52.545), control2: pt(74.962, 52.454))
        p.addCurve(to: pt(73.409, 50.559), control1: pt(73.963, 51.868), control2: pt(73.73, 51.54))
        p.addCurve(to: pt(69.187, 43.828), control1: pt(72.635, 48.201), control2: pt(71.063, 45.694))
        p.addCurve(to: pt(65.224, 40.913), control1: pt(67.793, 42.44), control2: pt(66.812, 41.719))
        p.addCurve(to: pt(59.072, 39.46), control1: pt(63.214, 39.895), control2: pt(61.405, 39.467))
        p.addCurve(to: pt(45.82, 48.216), control1: pt(53.469, 39.444), control2: pt(48.38, 42.807))
        p.addCurve(to: pt(44.819, 50.746), control1: pt(45.527, 48.835), control2: pt(45.076, 49.975))
        p.addCurve(to: pt(43.225, 53.484), control1: pt(44.313, 52.265), control2: pt(43.927, 52.928))
        p.addCurve(to: pt(40.162, 54.441), control1: pt(42.427, 54.117), control2: pt(41.819, 54.306))
        p.addCurve(to: pt(35.827, 55.294), control1: pt(38.306, 54.59), control2: pt(37.206, 54.807))
        p.addCurve(to: pt(30.16, 58.854), control1: pt(33.616, 56.074), control2: pt(31.797, 57.216))
        p.addCurve(to: pt(26.618, 64.706), control1: pt(28.411, 60.602), control2: pt(27.325, 62.396))
        p.addCurve(to: pt(26.288, 67.795), control1: pt(26.324, 65.665), control2: pt(26.296, 65.938))
        p.addCurve(to: pt(27.176, 72.548), control1: pt(26.279, 70.092), control2: pt(26.4, 70.74))
        p.addCurve(to: pt(34.447, 79.879), control1: pt(28.463, 75.547), control2: pt(31.091, 78.196))
        p.addCurve(to: pt(38.416, 81.396), control1: pt(35.333, 80.322), control2: pt(38.141, 81.396))
        p.addCurve(to: pt(37.679, 80.564), control1: pt(38.452, 81.396), control2: pt(38.12, 81.022))
        p.addCurve(to: pt(36.06, 77.585), control1: pt(36.819, 79.674), control2: pt(36.3, 78.719))
        p.addCurve(to: pt(35.927, 69.856), control1: pt(35.969, 77.156), control2: pt(35.926, 74.646))
        p.addCurve(to: pt(36.111, 61.995), control1: pt(35.93, 63.952), control2: pt(35.96, 62.634))
        p.addCurve(to: pt(40.303, 57.614), control1: pt(36.612, 59.868), control2: pt(38.259, 58.147))
        p.addCurve(to: pt(52.06, 57.609), control1: pt(41.329, 57.346), control2: pt(51.163, 57.343))
        p.addCurve(to: pt(54.611, 59.395), control1: pt(52.967, 57.877), control2: pt(54.05, 58.637))
        p.addCurve(to: pt(60.85, 60.546), control1: pt(55.448, 60.529), control2: pt(55.166, 60.478))
        p.addCurve(to: pt(66.293, 60.818), control1: pt(65.271, 60.599), control2: pt(65.876, 60.63))
        p.addCurve(to: pt(68.184, 62.675), control1: pt(67.129, 61.195), control2: pt(67.762, 61.817))
        p.addCurve(to: pt(68.566, 65.098), control1: pt(68.574, 63.471), control2: pt(68.579, 63.497))
        p.addCurve(to: pt(66.405, 73.377), control1: pt(68.542, 67.926), control2: pt(67.86, 70.541))
        p.addCurve(to: pt(58.394, 81.818), control1: pt(64.711, 76.682), control2: pt(61.989, 79.549))
        p.addCurve(to: pt(46.89, 86.433), control1: pt(55.646, 83.551), control2: pt(51.384, 85.261))
        p.addCurve(to: pt(39.641, 87.449), control1: pt(43.86, 87.224), control2: pt(42.551, 87.407))
        p.addCurve(to: pt(36.705, 87.437), control1: pt(38.224, 87.47), control2: pt(36.903, 87.464))
        p.closeSubpath()
        p.move(to: pt(54.149, 75.439))
        p.addCurve(to: pt(54.695, 74.815), control1: pt(54.34, 75.328), control2: pt(54.586, 75.046))
        p.addCurve(to: pt(54.256, 72.458), control1: pt(54.892, 74.399), control2: pt(54.889, 74.38))
        p.addLine(to: pt(53.619, 70.521))
        p.addLine(to: pt(54.046, 70.145))
        p.addCurve(to: pt(53.421, 65.824), control1: pt(55.396, 68.96), control2: pt(55.061, 66.651))
        p.addCurve(to: pt(51.59, 65.595), control1: pt(52.8, 65.511), control2: pt(52.289, 65.448))
        p.addCurve(to: pt(50.35, 66.342), control1: pt(51.084, 65.703), control2: pt(50.847, 65.846))
        p.addCurve(to: pt(49.603, 67.582), control1: pt(49.854, 66.839), control2: pt(49.711, 67.076))
        p.addCurve(to: pt(50.394, 70.152), control1: pt(49.391, 68.584), control2: pt(49.627, 69.352))
        p.addLine(to: pt(50.816, 70.593))
        p.addLine(to: pt(50.261, 72.267))
        p.addCurve(to: pt(49.918, 75.119), control1: pt(49.668, 74.06), control2: pt(49.589, 74.714))
        p.addCurve(to: pt(52.205, 75.64), control1: pt(50.29, 75.575), control2: pt(50.561, 75.637))
        p.addCurve(to: pt(54.149, 75.439), control1: pt(53.501, 75.643), control2: pt(53.869, 75.606))
        p.closeSubpath()
        return p
    }

    nonisolated static func wing(_ k: CGFloat) -> Path {
        let pt = { (x: CGFloat, y: CGFloat) in CGPoint(x: x * k, y: y * k) }
        var p = Path()
        p.move(to: pt(70.158, 69.203))
        p.addCurve(to: pt(70.751, 65.099), control1: pt(70.251, 68.199), control2: pt(70.565, 66.026))
        p.addCurve(to: pt(73.328, 58.777), control1: pt(71.149, 63.121), control2: pt(72.302, 60.292))
        p.addCurve(to: pt(78.165, 54.022), control1: pt(74.5, 57.044), control2: pt(76.302, 55.273))
        p.addCurve(to: pt(82.479, 51.74), control1: pt(78.627, 53.712), control2: pt(80.568, 52.685))
        p.addCurve(to: pt(92.349, 45.015), control1: pt(87.411, 49.301), control2: pt(89.887, 47.614))
        p.addCurve(to: pt(95.285, 41.049), control1: pt(93.573, 43.724), control2: pt(94.711, 42.186))
        p.addCurve(to: pt(98.179, 39.127), control1: pt(95.991, 39.649), control2: pt(96.928, 39.026))
        p.addCurve(to: pt(101.215, 49.614), control1: pt(101.566, 39.399), control2: pt(103.029, 44.448))
        p.addCurve(to: pt(94.041, 57.671), control1: pt(99.946, 53.23), control2: pt(97.577, 55.892))
        p.addCurve(to: pt(86.134, 60.306), control1: pt(92.236, 58.579), control2: pt(89.862, 59.37))
        p.addCurve(to: pt(73.792, 65.93), control1: pt(80.056, 61.832), control2: pt(76.913, 63.263))
        p.addCurve(to: pt(70.521, 69.382), control1: pt(72.689, 66.87), control2: pt(71.064, 68.586))
        p.addCurve(to: pt(70.181, 69.771), control1: pt(70.376, 69.596), control2: pt(70.223, 69.771))
        p.addCurve(to: pt(70.158, 69.203), control1: pt(70.14, 69.772), control2: pt(70.13, 69.516))
        p.closeSubpath()
        p.move(to: pt(55.039, 87.913))
        p.addCurve(to: pt(51.195, 87.176), control1: pt(53.488, 87.748), control2: pt(51.084, 87.288))
        p.addCurve(to: pt(53.021, 86.535), control1: pt(51.221, 87.15), control2: pt(52.043, 86.862))
        p.addCurve(to: pt(59.652, 83.411), control1: pt(54.946, 85.893), control2: pt(58.01, 84.449))
        p.addCurve(to: pt(64.415, 79.669), control1: pt(61.332, 82.348), control2: pt(62.952, 81.075))
        p.addCurve(to: pt(69.147, 74.086), control1: pt(66.076, 78.072), control2: pt(67.225, 76.716))
        p.addCurve(to: pt(71.559, 70.982), control1: pt(69.941, 72.998), control2: pt(71.027, 71.602))
        p.addCurve(to: pt(81.161, 64.62), control1: pt(73.994, 68.145), control2: pt(77.323, 65.939))
        p.addCurve(to: pt(86.363, 63.175), control1: pt(81.952, 64.348), control2: pt(84.293, 63.698))
        p.addCurve(to: pt(91.395, 61.79), control1: pt(88.433, 62.651), control2: pt(90.698, 62.028))
        p.addCurve(to: pt(96.997, 58.732), control1: pt(93.538, 61.057), control2: pt(95.628, 59.917))
        p.addCurve(to: pt(99.847, 58.062), control1: pt(98.091, 57.785), control2: pt(98.986, 57.574))
        p.addCurve(to: pt(99.591, 64.59), control1: pt(101.398, 58.941), control2: pt(101.283, 61.895))
        p.addCurve(to: pt(94.162, 69.385), control1: pt(98.284, 66.673), control2: pt(96.613, 68.149))
        p.addCurve(to: pt(84.665, 71.511), control1: pt(91.788, 70.583), control2: pt(89.503, 71.094))
        p.addCurve(to: pt(79.349, 72.352), control1: pt(82.231, 71.722), control2: pt(80.903, 71.932))
        p.addCurve(to: pt(71.412, 76.782), control1: pt(76.224, 73.197), control2: pt(73.679, 74.617))
        p.addCurve(to: pt(68.879, 79.659), control1: pt(70.373, 77.776), control2: pt(68.879, 79.471))
        p.addCurve(to: pt(69.328, 79.384), control1: pt(68.879, 79.703), control2: pt(69.081, 79.579))
        p.addCurve(to: pt(75.045, 76.186), control1: pt(70.675, 78.322), control2: pt(73.179, 76.921))
        p.addCurve(to: pt(81.82, 74.574), control1: pt(76.891, 75.457), control2: pt(79.529, 74.829))
        p.addCurve(to: pt(84.636, 74.26), control1: pt(82.447, 74.504), control2: pt(83.713, 74.363))
        p.addCurve(to: pt(89.762, 73.18), control1: pt(86.913, 74.005), control2: pt(88.487, 73.673))
        p.addCurve(to: pt(92.153, 73.118), control1: pt(91.108, 72.662), control2: pt(91.627, 72.647))
        p.addCurve(to: pt(92.542, 74.346), control1: pt(92.528, 73.454), control2: pt(92.544, 73.504))
        p.addCurve(to: pt(92.091, 76.063), control1: pt(92.54, 75.128), control2: pt(92.491, 75.317))
        p.addCurve(to: pt(83.887, 81.747), control1: pt(90.637, 78.793), control2: pt(87.81, 80.75))
        p.addCurve(to: pt(80.562, 82.412), control1: pt(83.376, 81.876), control2: pt(81.88, 82.176))
        p.addCurve(to: pt(71.695, 84.818), control1: pt(77.272, 83.004), control2: pt(75.601, 83.457))
        p.addCurve(to: pt(60.97, 87.683), control1: pt(66.682, 86.564), control2: pt(64.148, 87.241))
        p.addCurve(to: pt(55.039, 87.913), control1: pt(59.612, 87.871), control2: pt(55.974, 88.013))
        p.closeSubpath()
        return p
    }
}
