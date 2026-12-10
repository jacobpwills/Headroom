use objc2::rc::Retained;
use objc2::AnyThread;
use objc2_app_kit::{NSBezierPath, NSColor, NSImage};
use objc2_foundation::{NSPoint, NSRect, NSSize};

/// Draws the minimal 18x18pt Headroom template logo for the macOS menu bar:
/// a clean circular vessel with an inset lower horizon fill and open headroom above.
pub fn create_menu_bar_icon() -> Retained<NSImage> {
    let size = NSSize::new(18.0, 18.0);
    let image = NSImage::initWithSize(NSImage::alloc(), size);

    #[allow(deprecated)]
    {
        image.lockFocus();

        let center = NSPoint::new(9.0, 9.0);
        let outer_r = 6.5_f64;
        let ring_rect = NSRect::new(
            NSPoint::new(center.x - outer_r, center.y - outer_r),
            NSSize::new(outer_r * 2.0, outer_r * 2.0),
        );
        let ring = NSBezierPath::bezierPathWithOvalInRect(ring_rect);
        ring.setLineWidth(1.55);
        NSColor::blackColor().setStroke();
        ring.stroke();

        // Inset lower horizon fill (leaving crisp negative headroom in the upper half)
        let inner_r = 4.35_f64;
        let dy = 0.75_f64; // horizon slightly below center -> ~58% open headroom
        let horizon_y = center.y - dy;
        let dx = (inner_r * inner_r - dy * dy).sqrt();
        let angle_deg = dy.atan2(dx).to_degrees();
        let start_angle = -angle_deg;
        let end_angle = -(180.0 - angle_deg);

        let fill = NSBezierPath::bezierPath();
        fill.moveToPoint(NSPoint::new(center.x - dx, horizon_y));
        fill.lineToPoint(NSPoint::new(center.x + dx, horizon_y));
        fill.appendBezierPathWithArcWithCenter_radius_startAngle_endAngle_clockwise(
            center,
            inner_r,
            start_angle,
            end_angle,
            true,
        );
        fill.closePath();

        NSColor::blackColor().setFill();
        fill.fill();

        image.unlockFocus();
    }

    image.setTemplate(true);
    image
}
