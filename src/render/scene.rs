use crate::math::{Mat4, Quat, Vec3, vec3, vec4};

/// Near pass far plane; anything beyond is drawn by the horizon pass.
pub const NEAR_FAR: f32 = 3500.0;
pub const HORIZON_FAR: f32 = 34000.0;
pub const NEAR_PLANE: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub pos: Vec3,
    pub rot: Quat,
    /// Vertical field of view in radians.
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
    pub horizon_far: f32,
}

impl Camera {
    /// Yaw about +Y (0 looks toward -Z), pitch positive looks up.
    pub fn yaw_pitch(pos: Vec3, yaw: f32, pitch: f32, fov_y_deg: f32) -> Camera {
        Camera {
            pos,
            rot: Quat::from_euler_yxz(yaw, pitch, 0.0),
            fov_y: fov_y_deg.to_radians(),
            near: NEAR_PLANE,
            far: NEAR_FAR,
            horizon_far: HORIZON_FAR,
        }
    }

    pub fn forward(&self) -> Vec3 {
        self.rot.forward()
    }

    pub fn view(&self) -> Mat4 {
        Mat4::look_at(self.pos, self.pos + self.rot.forward(), self.rot.up())
    }
}

/// A point light, or a spot light when `spot` is set. Colour is linear HDR (intensity included).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub pos: Vec3,
    pub color: Vec3,
    pub radius: f32,
    pub spot: Option<Spot>,
    /// Size in metres of the additive glow sprite drawn at the light; 0 draws none.
    pub flare: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub dir: Vec3,
    pub cos_inner: f32,
    pub cos_outer: f32,
}

impl Light {
    pub fn point(pos: Vec3, color: Vec3, radius: f32) -> Light {
        Light { pos, color, radius, spot: None, flare: 0.0 }
    }

    pub fn spot(pos: Vec3, dir: Vec3, color: Vec3, radius: f32, cos_inner: f32, cos_outer: f32) -> Light {
        Light { pos, color, radius, spot: Some(Spot { dir: dir.normalize_or(Vec3::Y), cos_inner, cos_outer }), flare: 0.0 }
    }

    /// Sodium-orange street lamp hanging at `pos`.
    pub fn street_lamp(pos: Vec3, on: f32) -> Light {
        Light { pos, color: vec3(1.0, 0.55, 0.2) * (5.0 * on), radius: 13.0, spot: Some(Spot { dir: -Vec3::Y, cos_inner: 0.7, cos_outer: 0.3 }), flare: 0.4 * on }
    }
}

/// Which vehicle lamps glow, matching `LightKind` order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VehicleLights {
    pub head: bool,
    pub tail: bool,
    pub brake: bool,
    pub indicator_left: bool,
    pub indicator_right: bool,
    pub reverse: bool,
    pub beacon_blue: bool,
    pub beacon_red: bool,
    pub sign: bool,
}

impl VehicleLights {
    pub const NIGHT: VehicleLights = VehicleLights { head: true, tail: true, brake: false, indicator_left: false, indicator_right: false, reverse: false, beacon_blue: false, beacon_red: false, sign: true };

    pub(crate) fn gates(&self) -> [f32; 12] {
        let b = |v: bool| if v { 1.0 } else { 0.0 };
        let tail = if self.brake { 1.0 } else if self.tail { 0.3 } else { 0.0 };
        [b(self.head), tail, b(self.brake), b(self.indicator_left), b(self.indicator_right), b(self.reverse), b(self.beacon_blue), b(self.beacon_red), b(self.sign), 0.0, 0.0, 0.0]
    }
}

/// Per-draw options. `Default` is opaque white tint, casting shadows, no distance limit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawOpts {
    pub tint: [f32; 4],
    pub cast_shadow: bool,
    /// Cull beyond this camera distance (metres, before the view-distance setting scales it).
    pub max_distance: f32,
    /// Ground height for grime toward the base of walls; `None` uses the bounds' bottom.
    pub ground_y: Option<f32>,
    /// Foliage sway amount (0 for rigid geometry).
    pub wind: f32,
}

impl Default for DrawOpts {
    fn default() -> Self {
        DrawOpts { tint: [1.0; 4], cast_shadow: true, max_distance: f32::MAX, ground_y: None, wind: 0.0 }
    }
}

/// Pose of a vehicle for one frame.
#[derive(Clone, Copy, Debug)]
pub struct VehicleDraw<'a> {
    pub world: Mat4,
    /// Opening angle per part, indexed like `VehicleMesh::parts`; missing entries are closed.
    pub part_angles: &'a [f32],
    /// Wheel roll angle in radians (positive rolls forward).
    pub wheel_spin: f32,
    pub steer: f32,
    /// Suspension offset per wheel in metres, indexed like `VehicleMesh::wheels`.
    pub wheel_drop: &'a [f32],
    pub lights: VehicleLights,
    /// Add real spot/point lights for head, brake and beacon lamps.
    pub cast_lights: bool,
}

impl VehicleDraw<'_> {
    pub fn at(world: Mat4, lights: VehicleLights) -> VehicleDraw<'static> {
        VehicleDraw { world, part_angles: &[], wheel_spin: 0.0, steer: 0.0, wheel_drop: &[], lights, cast_lights: true }
    }
}

pub(crate) fn affine(rows: &[[f32; 4]; 3]) -> Mat4 {
    let [a, b, c] = *rows;
    Mat4::from_cols(vec4(a[0], b[0], c[0], 0.0), vec4(a[1], b[1], c[1], 0.0), vec4(a[2], b[2], c[2], 0.0), vec4(a[3], b[3], c[3], 1.0))
}

pub(crate) fn rows_offset(m: &Mat4, origin: Vec3) -> [[f32; 4]; 3] {
    let mut r = m.rows3();
    let [a, b, c] = &mut r;
    a[3] -= origin.x;
    b[3] -= origin.y;
    c[3] -= origin.z;
    r
}
