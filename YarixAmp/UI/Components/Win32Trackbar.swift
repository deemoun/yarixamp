import SwiftUI
import AppKit

// MARK: - Win32 Trackbar (slider)
/// Sunken groove with a raised rectangular thumb, as in Win32 trackbar controls.
public struct Win32Slider: View {
    @Binding public var value: Double
    public let range: ClosedRange<Double>
    public var step: Double
    
    @Environment(\.isEnabled) private var isEnabled
    private let thumbWidth: CGFloat = 11
    private let thumbHeight: CGFloat = 21
    
    public init(value: Binding<Double>, in range: ClosedRange<Double>, step: Double = 0) {
        self._value = value
        self.range = range
        self.step = step
    }
    
    public var body: some View {
        GeometryReader { geo in
            let travel = max(1, geo.size.width - thumbWidth)
            let span = range.upperBound - range.lowerBound
            let fraction = span > 0 ? (value - range.lowerBound) / span : 0
            ZStack(alignment: .leading) {
                Rectangle()
                    .fill(Color.white)
                    .frame(height: 4)
                    .win32Sunken()
                    .padding(.horizontal, thumbWidth / 2)
                Rectangle()
                    .fill(Win32Colors.dialogBg)
                    .frame(width: thumbWidth, height: thumbHeight)
                    .win32Raised()
                    .offset(x: CGFloat(fraction) * travel)
            }
            .frame(height: geo.size.height)
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0).onChanged { drag in
                guard isEnabled, span > 0 else { return }
                let f = min(1, max(0, Double((drag.location.x - thumbWidth / 2) / travel)))
                var newValue = range.lowerBound + f * span
                if step > 0 {
                    newValue = (newValue / step).rounded() * step
                }
                value = min(range.upperBound, max(range.lowerBound, newValue))
            })
        }
        .frame(height: thumbHeight)
        .opacity(isEnabled ? 1 : 0.6)
    }
}
