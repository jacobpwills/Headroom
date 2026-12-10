use objc2::rc::Retained;
use objc2::AnyThread;
use objc2_app_kit::{NSBezierPath, NSColor, NSImage};
use objc2_foundation::{NSPoint, NSRect, NSSize};

/// Draws a crisp 18x18pt template icon for the macOS menu bar.
/// Design: a sleek ceiling bar ("headroom") above three minimal rounded meter bars.
pub fn create_menu_bar_icon() -> Retained<NSImage> {
    let size = NSSize::new(18.0, 18.0);
    let image = NSImage::initWithSize(NSImage::alloc(), size);

    #[allow(deprecated)]
    {
        image.lockFocus();

        NSColor::blackColor().setFill();

        // Top ceiling line (the "headroom" cap)
        let ceiling = NSRect::new(NSPoint::new(2.2, 13.8), NSSize::new(13.6, 1.8));
        let ceiling_path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(ceiling, 0.9, 0.9);
        ceiling_path.fill();

        // Three slim vertical gauge bars beneath the ceiling with clean headroom gap
        let bars = [
            NSRect::new(NSPoint::new(2.8, 2.6), NSSize::new(2.8, 8.6)),
            NSRect::new(NSPoint::new(7.6, 2.6), NSSize::new(2.8, 5.8)),
            NSRect::new(NSPoint::new(12.4, 2.6), NSSize::new(2.8, 9.8)),
        ];

        for rect in bars {
            let path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, 1.2, 1.2);
            path.fill();
        }

        image.unlockFocus();
    }

    image.setTemplate(true);
    image
}
