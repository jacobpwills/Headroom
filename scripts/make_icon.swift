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

// macOS squircle background with subtle dark obsidian gradient
let inset: CGFloat = 92
let bgRect = NSRect(x: inset, y: inset, width: size.width - inset * 2, height: size.height - inset * 2)
let bgPath = NSBezierPath(roundedRect: bgRect, xRadius: 196, yRadius: 196)

let grad = NSGradient(colors: [
    NSColor(calibratedRed: 0.14, green: 0.15, blue: 0.18, alpha: 1.0),
    NSColor(calibratedRed: 0.06, green: 0.065, blue: 0.08, alpha: 1.0)
])!
grad.draw(in: bgPath, angle: -90)

// Subtle top highlight rim
NSColor(calibratedWhite: 1.0, alpha: 0.14).setStroke()
bgPath.lineWidth = 4
bgPath.stroke()

// Headroom ceiling bar (crisp off-white)
NSColor(calibratedWhite: 0.96, alpha: 1.0).setFill()
let ceiling = NSRect(x: 248, y: 716, width: 528, height: 64)
NSBezierPath(roundedRect: ceiling, xRadius: 32, yRadius: 32).fill()

// Three vertical headroom bars with subtle semantic accents
let bars: [(NSRect, NSColor)] = [
    (NSRect(x: 274, y: 244, width: 108, height: 344), NSColor(calibratedRed: 0.25, green: 0.84, blue: 0.42, alpha: 1.0)),
    (NSRect(x: 458, y: 244, width: 108, height: 238), NSColor(calibratedWhite: 0.94, alpha: 0.92)),
    (NSRect(x: 642, y: 244, width: 108, height: 396), NSColor(calibratedWhite: 0.94, alpha: 0.92)),
]

for (rect, color) in bars {
    color.setFill()
    NSBezierPath(roundedRect: rect, xRadius: 46, yRadius: 46).fill()
}

NSGraphicsContext.restoreGraphicsState()

guard let png = rep.representation(using: .png, properties: [:]) else {
    fputs("Failed to encode PNG\n", stderr)
    exit(1)
}
try png.write(to: URL(fileURLWithPath: outPath))
