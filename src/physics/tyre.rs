//! Tyre forces (a reduced Pacejka "magic formula" with a friction ellipse) and the automatic
//! gearbox decision logic.

/// Magic-formula curve: `sin(c * atan(b * x - e * (b * x - atan(b * x))))`, peaking at `peak`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    pub b: f32,
    pub c: f32,
    pub e: f32,
    pub peak: f32,
}

pub const LONGITUDINAL: Curve = Curve { b: 18.0, c: 1.5, e: 0.3, peak: 0.111 };
pub const LATERAL: Curve = Curve { b: 13.0, c: 1.38, e: -0.2, peak: 0.151 };

impl Curve {
    /// Normalised force (peak 1) for slip `x`.
    pub fn eval(&self, x: f32) -> f32 {
        let bx = self.b * x;
        (self.c * (bx - self.e * (bx - bx.atan())).atan()).sin()
    }

    /// Numerical peak of the curve, for checking `peak`.
    pub fn find_peak(&self) -> f32 {
        let mut best = (0.0f32, 0.0f32);
        for i in 1..400 {
            let x = i as f32 * 0.002;
            let f = self.eval(x);
            if f > best.1 {
                best = (x, f);
            }
        }
        best.0
    }
}

/// Combined-slip tyre forces. `slip_ratio` is (ωr − v)/|v|, `slip_angle` in radians (positive when
/// the contact patch slides to the tyre's right), `load` in N, `mu` the friction coefficient.
/// Returns (longitudinal, lateral) force in N; lateral opposes the slip.
pub fn forces(slip_ratio: f32, slip_angle: f32, load: f32, mu: f32) -> (f32, f32) {
    if load <= 0.0 {
        return (0.0, 0.0);
    }
    let d = mu * load;
    let sx = slip_ratio / LONGITUDINAL.peak;
    let sy = slip_angle / LATERAL.peak;
    let s = sx.hypot(sy);
    if s <= 1e-6 {
        return (0.0, 0.0);
    }
    let fx = sx / s * LONGITUDINAL.eval(s * LONGITUDINAL.peak) * d;
    let fy = -sy / s * LATERAL.eval(s * LATERAL.peak) * d;
    (fx, fy)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shift {
    Hold,
    Up,
    Down,
}

/// Automatic gearbox policy. `gear` is 1-based, `rpm` the engine speed in that gear,
/// `rpm_below` what the engine would turn one gear lower.
pub fn shift_decision(gear: usize, gears: usize, rpm: f32, rpm_below: f32, throttle: f32, idle: f32, redline: f32) -> Shift {
    let up_at = redline * (0.4 + 0.52 * throttle.clamp(0.0, 1.0));
    if gear < gears && rpm > up_at {
        return Shift::Up;
    }
    if gear > 1 {
        let down_at = (idle * 1.5).max(redline * (0.22 + 0.2 * throttle.clamp(0.0, 1.0)));
        if rpm < down_at && rpm_below < redline * 0.85 {
            return Shift::Down;
        }
        if throttle > 0.95 && rpm_below < redline * 0.7 && rpm < redline * 0.45 {
            return Shift::Down;
        }
    }
    Shift::Hold
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_peak_where_tyres_do() {
        let px = LONGITUDINAL.find_peak();
        let py = LATERAL.find_peak();
        assert!(px > 0.07 && px < 0.16, "{px}");
        assert!(py > 0.1 && py < 0.2, "{py} rad");
        assert!((LONGITUDINAL.peak - px).abs() < 0.005, "{px}");
        assert!((LATERAL.peak - py).abs() < 0.005, "{py}");
        assert!(LONGITUDINAL.eval(1.0) > 0.6 && LONGITUDINAL.eval(1.0) < 0.9, "locked wheel keeps most grip");
        assert!(LATERAL.eval(0.6) > 0.7, "sliding sideways still grips");
        assert!(LONGITUDINAL.eval(-0.1) < 0.0);
    }

    #[test]
    fn friction_ellipse() {
        let load = 4000.0;
        let (fx, fy) = forces(0.0, 0.05, load, 1.0);
        assert!(fx.abs() < 1.0 && fy < -1000.0, "lateral force opposes slip");
        let (_, fy_locked) = forces(-1.0, 0.05, load, 1.0);
        assert!(fy_locked.abs() < fy.abs() * 0.5, "a locked wheel loses side grip: {fy_locked} vs {fy}");
        for &(k, a) in &[(0.1, 0.1), (-0.5, 0.3), (1.0, -0.5), (0.02, 0.0)] {
            let (x, y) = forces(k, a, load, 0.9);
            assert!(x.hypot(y) <= load * 0.9 + 1.0);
        }
        assert_eq!(forces(0.5, 0.5, 0.0, 1.0), (0.0, 0.0));
    }

    #[test]
    fn gearbox_shifts_with_hysteresis() {
        let (idle, red) = (800.0, 6500.0);
        assert_eq!(shift_decision(1, 5, 6200.0, 0.0, 1.0, idle, red), Shift::Up);
        assert_eq!(shift_decision(1, 5, 3500.0, 0.0, 0.2, idle, red), Shift::Up);
        assert_eq!(shift_decision(2, 5, 4000.0, 7000.0, 1.0, idle, red), Shift::Hold);
        assert_eq!(shift_decision(3, 5, 1100.0, 1600.0, 0.0, idle, red), Shift::Down);
        assert_eq!(shift_decision(5, 5, 6400.0, 8000.0, 1.0, idle, red), Shift::Hold);
        assert_eq!(shift_decision(4, 5, 2500.0, 3400.0, 1.0, idle, red), Shift::Down, "kickdown");
        for g in 1..5usize {
            for rpm in [900.0, 2000.0, 3500.0, 5000.0, 6000.0] {
                if shift_decision(g, 5, rpm, rpm * 1.4, 0.5, idle, red) == Shift::Up {
                    let after = rpm / 1.4;
                    assert_ne!(shift_decision(g + 1, 5, after, rpm, 0.5, idle, red), Shift::Down, "would hunt at {rpm} in {g}");
                }
            }
        }
    }
}
