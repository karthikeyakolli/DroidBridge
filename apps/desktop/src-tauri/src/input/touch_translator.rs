use crate::input::models::MAX_SIMULTANEOUS_POINTERS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayGeometry {
    pub base_width: u32,
    pub base_height: u32,
    pub landscape: bool,
}

impl DisplayGeometry {
    pub fn new(width: u32, height: u32, orientation: &str) -> Result<Self, String> {
        if width == 0 || height == 0 {
            return Err("Android display dimensions must be non-zero.".to_string());
        }
        let min_dim = width.min(height);
        let max_dim = width.max(height);
        let landscape = orientation.eq_ignore_ascii_case("landscape")
            || orientation.eq_ignore_ascii_case("reverse_landscape");
        Ok(Self {
            base_width: min_dim,
            base_height: max_dim,
            landscape,
        })
    }

    pub fn active_dimensions(self) -> (u32, u32) {
        if self.landscape {
            (self.base_height, self.base_width)
        } else {
            (self.base_width, self.base_height)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DevicePoint {
    pub x: i32,
    pub y: i32,
    pub screen_width: u16,
    pub screen_height: u16,
}

#[derive(Debug, Clone)]
pub struct TouchEventTranslator {
    geometry: DisplayGeometry,
}

impl TouchEventTranslator {
    pub fn new(geometry: DisplayGeometry) -> Self {
        Self { geometry }
    }

    pub fn set_orientation(&mut self, orientation: &str) {
        self.geometry.landscape = orientation.eq_ignore_ascii_case("landscape")
            || orientation.eq_ignore_ascii_case("reverse_landscape");
    }

    pub fn set_dimensions(&mut self, width: u32, height: u32, orientation: &str) -> Result<(), String> {
        self.geometry = DisplayGeometry::new(width, height, orientation)?;
        Ok(())
    }

    pub fn active_dimensions(&self) -> (u32, u32) {
        self.geometry.active_dimensions()
    }

    pub fn orientation_name(&self) -> &'static str {
        if self.geometry.landscape {
            "landscape"
        } else {
            "portrait"
        }
    }

    /// Maps normalized `(0.0..=1.0, 0.0..=1.0)` coordinates into active Android display pixels.
    pub fn normalized_to_device(&self, norm_x: f64, norm_y: f64) -> Result<DevicePoint, String> {
        if !norm_x.is_finite() || !norm_y.is_finite() {
            return Err("Touch coordinates must be finite numbers.".to_string());
        }
        if !(0.0..=1.0).contains(&norm_x) || !(0.0..=1.0).contains(&norm_y) {
            return Err(format!(
                "Normalized coordinates ({norm_x:.3}, {norm_y:.3}) out of range 0.0..=1.0."
            ));
        }

        let (w, h) = self.geometry.active_dimensions();
        let clamped_w = w.min(u16::MAX as u32) as u16;
        let clamped_h = h.min(u16::MAX as u32) as u16;
        let max_x = (w.saturating_sub(1)) as f64;
        let max_y = (h.saturating_sub(1)) as f64;

        Ok(DevicePoint {
            x: (norm_x * max_x).round() as i32,
            y: (norm_y * max_y).round() as i32,
            screen_width: clamped_w,
            screen_height: clamped_h,
        })
    }

    /// Computes normalized offset for a 4-way directional pad centered at `(cx, cy)`.
    pub fn directional_offset(
        cx: f64,
        cy: f64,
        radius_x: f64,
        radius_y: f64,
        up: bool,
        down: bool,
        left: bool,
        right: bool,
    ) -> (f64, f64) {
        let mut dx: f64 = (if right { 1.0 } else { 0.0 }) - (if left { 1.0 } else { 0.0 });
        let mut dy: f64 = (if down { 1.0 } else { 0.0 }) - (if up { 1.0 } else { 0.0 });
        let mag = (dx * dx + dy * dy).sqrt();
        if mag > 1.0 {
            dx /= mag;
            dy /= mag;
        }
        let target_x = (cx + dx * radius_x).clamp(0.0, 1.0);
        let target_y = (cy + dy * radius_y).clamp(0.0, 1.0);
        (target_x, target_y)
    }

    /// Generates evenly spaced drag waypoints between normalized start and end points.
    pub fn drag_waypoints(
        start_x: f64,
        start_y: f64,
        end_x: f64,
        end_y: f64,
        steps: usize,
    ) -> Vec<(f64, f64)> {
        let count = steps.clamp(2, 16);
        let mut points = Vec::with_capacity(count + 1);
        for i in 0..=count {
            let t = (i as f64) / (count as f64);
            let px = (start_x + (end_x - start_x) * t).clamp(0.0, 1.0);
            let py = (start_y + (end_y - start_y) * t).clamp(0.0, 1.0);
            points.push((px, py));
        }
        points
    }

    pub fn pointer_id_for_slot(slot: usize) -> Option<i64> {
        if slot < MAX_SIMULTANEOUS_POINTERS {
            Some(1000 + slot as i64)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_normalized_coordinates_in_portrait_and_landscape() {
        let geom = DisplayGeometry::new(1080, 2400, "portrait").unwrap();
        let mut translator = TouchEventTranslator::new(geom);

        let pt = translator.normalized_to_device(0.5, 0.5).unwrap();
        assert_eq!(pt.screen_width, 1080);
        assert_eq!(pt.screen_height, 2400);
        assert_eq!(pt.x, 540);
        assert_eq!(pt.y, 1200);

        translator.set_orientation("landscape");
        let ls = translator.normalized_to_device(0.5, 0.25).unwrap();
        assert_eq!(ls.screen_width, 2400);
        assert_eq!(ls.screen_height, 1080);
        assert_eq!(ls.x, 1200);
        assert_eq!(ls.y, 270);
    }

    #[test]
    fn rejects_invalid_or_out_of_bounds_coordinates() {
        let geom = DisplayGeometry::new(1080, 2400, "portrait").unwrap();
        let translator = TouchEventTranslator::new(geom);
        assert!(translator.normalized_to_device(-0.01, 0.5).is_err());
        assert!(translator.normalized_to_device(0.5, 1.2).is_err());
        assert!(translator.normalized_to_device(f64::NAN, 0.5).is_err());
    }

    #[test]
    fn normalizes_diagonal_directional_vector_and_caps_pointer_slots() {
        let (x, y) = TouchEventTranslator::directional_offset(0.5, 0.5, 0.1, 0.1, true, false, false, true);
        // Diagonal unit vector (1/sqrt(2), -1/sqrt(2)) * 0.1
        assert!((x - 0.5707).abs() < 0.002);
        assert!((y - 0.4293).abs() < 0.002);

        assert_eq!(TouchEventTranslator::pointer_id_for_slot(0), Some(1000));
        assert_eq!(TouchEventTranslator::pointer_id_for_slot(7), Some(1007));
        assert_eq!(TouchEventTranslator::pointer_id_for_slot(8), None);
    }

    #[test]
    fn maps_exact_corners_and_handles_dynamic_dimension_switches() {
        let geom = DisplayGeometry::new(576, 1280, "portrait").unwrap();
        let mut translator = TouchEventTranslator::new(geom);

        let tl = translator.normalized_to_device(0.0, 0.0).unwrap();
        assert_eq!((tl.x, tl.y), (0, 0));

        let br = translator.normalized_to_device(1.0, 1.0).unwrap();
        assert_eq!((br.x, br.y), (575, 1279));

        translator.set_dimensions(1280, 576, "landscape").unwrap();
        assert_eq!(translator.active_dimensions(), (1280, 576));
        let ls_br = translator.normalized_to_device(1.0, 1.0).unwrap();
        assert_eq!((ls_br.x, ls_br.y), (1279, 575));
    }
}
