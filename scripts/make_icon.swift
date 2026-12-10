import AppKit
import Foundation

guard CommandLine.arguments.count > 1 else {
    fputs("Usage: make_icon.swift <output-png-path>\n", stderr)
    exit(1)
}

let outPath = CommandLine.arguments[1]
let size = NSSize(width: 1024, height: 1024)
let rep = NSBitmapImageRep(
    bitmapDataPlanes: nil,
    pixelsWide: 1024,
    pixelsHigh: 1024,
    bitsPerSample: 8,
    samplesPerPixel: 4,
    hasAlpha: true,
    isPlanar: false,
    colorSpaceName: .deviceRGB,
    bytesPerRow: 0,
    bitsPerPixel: 0
)!

NSGraphicsContext.saveGraphicsState()
let ctx = NSGraphicsContext(bitmapImageRep: rep)!
NSGraphicsContext.current = ctx

// macOS squircle with deep obsidian radial-feel gradient
let inset: CGFloat = 92
let bgRect = NSRect(x: inset, y: inset, width: size.width - inset * 2, height: size.height - inset * 2)
let bgPath = NSBezierPath(roundedRect: bgRect, xRadius: 196, yRadius: 196)

let bgGrad = NSGradient(colors: [
    NSColor(calibratedRed: 0.13, green: 0.14, blue: 0.17, alpha: 1.0),
    NSColor(calibratedRed: 0.05, green: 0.055, blue: 0.07, alpha: 1.0)
])!
bgGrad.draw(in: bgPath, angle: -90)

// Subtle soft ambient glow behind the lower horizon fill
NSGraphicsContext.saveGraphicsState()
bgPath.addClip()
let glowGrad = NSGradient(colors: [
    NSColor(calibratedRed: 0.22, green: 0.88, blue: 0.62, alpha: 0.16),
    NSColor(calibratedRed: 0.22, green: 0.88, blue: 0.62, alpha: 0.0)
])!
glowGrad.draw(fromCenter: NSPoint(x: 512, y: 390), radius: 0, toCenter: NSPoint(x: 512, y: 390), radius: 340, options: [])
NSGraphicsContext.restoreGraphicsState()

// Hairline outer rim highlight
NSColor(calibratedWhite: 1.0, alpha: 0.13).setStroke()
bgPath.lineWidth = 4
bgPath.stroke()

// Precision outer ring (the Headroom vessel)
let center = NSPoint(x: 512, y: 512)
let outerRadius: CGFloat = 258
let ringRect = NSRect(
    x: center.x - outerRadius,
    y: center.y - outerRadius,
    width: outerRadius * 2,
    height: outerRadius * 2
)
let ringPath = NSBezierPath(ovalIn: ringRect)
NSColor(calibratedWhite: 0.96, alpha: 0.96).setStroke()
ringPath.lineWidth = 54
ringPath.stroke()

// Inset lower horizon fill (leaving crisp open headroom above)
let innerRadius: CGFloat = 178
let horizonY: CGFloat = center.y - 30 // ~42% filled, ~58% open headroom
let dy = center.y - horizonY
let dx = sqrt(innerRadius * innerRadius - dy * dy)
let startAngle = -atan2(dy, dx) * 180.0 / .pi          // right edge
let endAngle = -(180.0 - atan2(dy, dx) * 180.0 / .pi)  // left edge

let fillPath = NSBezierPath()
fillPath.move(to: NSPoint(x: center.x - dx, y: horizonY))
fillPath.line(to: NSPoint(x: center.x + dx, y: horizonY))
fillPath.appendArc(withCenter: center, radius: innerRadius, startAngle: startAngle, endAngle: endAngle, clockwise: true)
fillPath.close()

let fillGrad = NSGradient(colors: [
    NSColor(calibratedRed: 0.28, green: 0.91, blue: 0.72, alpha: 1.0),
    NSColor(calibratedRed: 0.15, green: 0.79, blue: 0.36, alpha: 1.0)
])!
fillGrad.draw(in: fillPath, angle: -90)

NSGraphicsContext.restoreGraphicsState()

guard let png = rep.representation(using: .png, properties: [:]) else {
    fputs("Failed to encode PNG\n", stderr)
    exit(1)
}
try png.write(to: URL(fileURLWithPath: outPath))
