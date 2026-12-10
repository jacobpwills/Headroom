use objc2::rc::Retained;
use objc2::AnyThread;
use objc2_app_kit::{NSBezierPath, NSColor, NSImage};
use objc2_foundation::{NSPoint, NSRect, NSSize};

/// Draws the crisp 18x18pt Headroom template logo for the macOS menu bar:
/// a floating ceiling bar above a minimal geometric H (representing remaining headroom).
pub fn create_menu_bar_icon() -> Retained<NSImage> {
    let size = NSSize::new(18.0, 18.0);
    let image = NSImage::initWithSize(NSImage::alloc(), size);

    #[allow(deprecated)]
    {
        image.lockFocus();

        NSColor::blackColor().setFill();

        // Floating ceiling bar across the top
        let ceiling = NSRect::new(NSPoint::new(2.25, 13.45), NSSize::new(13.5, 1.95));
        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(ceiling, 0.975, 0.975).fill();

        // Minimal geometric H beneath a clean headroom gap
        let left_pillar = NSRect::new(NSPoint::new(3.75, 2.6), NSSize::new(2.1, 8.25));
        let right_pillar = NSRect::new(NSPoint::new(12.15, 2.6), NSSize::new(2.1, 8.25));
        let crossbar = NSRect::new(NSPoint::new(4.8, 5.75), NSSize::new(8.4, 1.95));

        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(left_pillar, 1.05, 1.05).fill();
        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(right_pillar, 1.05, 1.05).fill();
        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(crossbar, 0.975, 0.975).fill();

        image.unlockFocus();
    }

    image.setTemplate(true);
    image
}
