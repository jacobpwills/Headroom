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

// macOS squircle background with obsidian gradient
let inset: CGFloat = 92
let bgRect = NSRect(x: inset, y: inset, width: size.width - inset * 2, height: size.height - inset * 2)
let bgPath = NSBezierPath(roundedRect: bgRect, xRadius: 196, yRadius: 196)

let grad = NSGradient(colors: [
    NSColor(calibratedRed: 0.14, green: 0.145, blue: 0.17, alpha: 1.0),
    NSColor(calibratedRed: 0.055, green: 0.06, blue: 0.075, alpha: 1.0)
])!
grad.draw(in: bgPath, angle: -90)

// Subtle rim highlight
NSColor(calibratedWhite: 1.0, alpha: 0.14).setStroke()
bgPath.lineWidth = 4
bgPath.stroke()

// Headroom floating ceiling bar (crisp off-white)
NSColor(calibratedWhite: 0.96, alpha: 1.0).setFill()
let ceiling = NSRect(x: 244, y: 710, width: 536, height: 68)
NSBezierPath(roundedRect: ceiling, xRadius: 34, yRadius: 34).fill()

// Crossbar drawn underneath the pillars so the vertical pillars cap it cleanly
NSColor(calibratedRed: 0.19, green: 0.82, blue: 0.35, alpha: 1.0).setFill()
let crossbar = NSRect(x: 344, y: 382, width: 336, height: 68)
NSBezierPath(roundedRect: crossbar, xRadius: 34, yRadius: 34).fill()

// Minimal geometric H pillars beneath the ceiling gap
NSColor(calibratedWhite: 0.96, alpha: 1.0).setFill()
let leftPillar = NSRect(x: 304, y: 246, width: 82, height: 340)
let rightPillar = NSRect(x: 638, y: 246, width: 82, height: 340)
NSBezierPath(roundedRect: leftPillar, xRadius: 41, yRadius: 41).fill()
NSBezierPath(roundedRect: rightPillar, xRadius: 41, yRadius: 41).fill()

NSGraphicsContext.restoreGraphicsState()

guard let png = rep.representation(using: .png, properties: [:]) else {
    fputs("Failed to encode PNG\n", stderr)
    exit(1)
}
try png.write(to: URL(fileURLWithPath: outPath))
