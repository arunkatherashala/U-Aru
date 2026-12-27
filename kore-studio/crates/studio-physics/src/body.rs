//! Bodies and their mass.

use crate::Hull;
use glam::{DVec3, Mat3, Quat, Vec3};
use std::f32::consts::PI;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Sphere {
        radius: f32,
    },
    /// Along the body's Y axis; `half` is half the length between the ball centres.
    Capsule {
        radius: f32,
        half: f32,
    },
    Convex(Arc<Hull>),
}

impl Shape {
    pub fn cuboid(half: Vec3) -> Shape {
        Shape::Convex(Arc::new(Hull::cuboid(half)))
    }

    /// Volume, centre of mass and inertia for density 1.
    pub fn mass(&self) -> (f32, Vec3, Mat3) {
        match self {
            Shape::Sphere { radius: r } => {
                let v = 4.0 / 3.0 * PI * r.powi(3);
                (v, Vec3::ZERO, Mat3::from_diagonal(Vec3::splat(0.4 * v * r * r)))
            }
            Shape::Capsule { radius: r, half } => {
                let l = 2.0 * half;
                let (tube, balls) = (PI * r * r * l, 4.0 / 3.0 * PI * r.powi(3));
                let y = tube * r * r * 0.5 + balls * 0.4 * r * r;
                let x = tube * (l * l / 12.0 + r * r / 4.0) + balls * (0.4 * r * r + half * half + 0.75 * half * r);
                (tube + balls, Vec3::ZERO, Mat3::from_diagonal(Vec3::new(x, y, x)))
            }
            Shape::Convex(h) => (h.volume, h.center, h.inertia),
        }
    }

    pub fn radius(&self) -> f32 {
        match self {
            Shape::Sphere { radius } => *radius,
            Shape::Capsule { radius, half } => radius + half,
            Shape::Convex(h) => h.radius,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Free,
    Fixed,
    /// Goes to the places given with [`crate::World::move_to`], whatever is in the way.
    Moved,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BodyDef {
    pub kind: Kind,
    pub shape: Shape,
    /// Place of the origin of the shape, not of its centre of mass.
    pub position: Vec3,
    pub rotation: Quat,
    pub velocity: Vec3,
    /// Radians per second.
    pub spin: Vec3,
    pub density: f32,
    pub friction: f32,
    pub bounce: f32,
    pub rolling: f32,
    pub asleep: bool,
}

impl BodyDef {
    pub fn new(kind: Kind, shape: Shape, position: Vec3) -> BodyDef {
        BodyDef {
            kind,
            shape,
            position,
            rotation: Quat::IDENTITY,
            velocity: Vec3::ZERO,
            spin: Vec3::ZERO,
            density: 500.0,
            friction: 0.6,
            bounce: 0.0,
            rolling: 0.0,
            asleep: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Body {
    pub kind: Kind,
    pub shape: Shape,
    /// Centre of mass in the shape's own space.
    pub(crate) center: Vec3,
    /// Centre of mass in the world. In 64 bits: far from the origin the steps
    /// of 32-bit numbers would shake stiff contacts.
    pub(crate) x: DVec3,
    pub(crate) q: Quat,
    pub(crate) v: Vec3,
    pub(crate) w: Vec3,
    pub(crate) mass: f32,
    pub(crate) inv_mass: f32,
    pub(crate) inertia: Mat3,
    pub(crate) inv_inertia: Mat3,
    pub(crate) friction: f32,
    pub(crate) bounce: f32,
    pub(crate) rolling: f32,
    pub(crate) asleep: bool,
    /// Seconds it has hardly moved.
    pub(crate) still: f32,
    /// Next place of a moved body: centre of mass and rotation.
    pub(crate) target: Option<(DVec3, Quat)>,
}

impl Body {
    pub(crate) fn new(d: BodyDef) -> Body {
        let (volume, center, inertia) = d.shape.mass();
        let free = d.kind == Kind::Free;
        let q = d.rotation.normalize();
        let mass = volume * d.density;
        let inertia = inertia * d.density;
        Body {
            kind: d.kind,
            x: (d.position + q * center).as_dvec3(),
            q,
            center,
            v: if free { d.velocity } else { Vec3::ZERO },
            w: if free { d.spin } else { Vec3::ZERO },
            mass,
            inv_mass: if free { 1.0 / mass } else { 0.0 },
            inertia,
            inv_inertia: if free { inertia.inverse() } else { Mat3::ZERO },
            friction: d.friction,
            bounce: d.bounce,
            rolling: d.rolling,
            asleep: d.asleep && free,
            still: 0.0,
            target: None,
            shape: d.shape,
        }
    }

    /// Place of the origin of the shape.
    pub fn position(&self) -> Vec3 {
        (self.x - (self.q * self.center).as_dvec3()).as_vec3()
    }
    pub fn rotation(&self) -> Quat {
        self.q
    }
    pub fn velocity(&self) -> Vec3 {
        self.v
    }
    pub fn spin(&self) -> Vec3 {
        self.w
    }
    pub fn mass(&self) -> f32 {
        self.mass
    }
    pub fn is_asleep(&self) -> bool {
        self.asleep
    }

    pub(crate) fn is_awake(&self) -> bool {
        self.kind == Kind::Moved || (self.kind == Kind::Free && !self.asleep)
    }

    pub(crate) fn world_inertia(&self) -> Mat3 {
        let r = Mat3::from_quat(self.q);
        r * self.inertia * r.transpose()
    }
    pub(crate) fn world_inv_inertia(&self) -> Mat3 {
        let r = Mat3::from_quat(self.q);
        r * self.inv_inertia * r.transpose()
    }

    /// Box around the body.
    pub(crate) fn bounds(&self) -> (Vec3, Vec3) {
        let x = self.x.as_vec3();
        match &self.shape {
            Shape::Sphere { radius } => (x - Vec3::splat(*radius), x + Vec3::splat(*radius)),
            Shape::Capsule { radius, half } => {
                let e = (self.q * Vec3::Y * *half).abs() + Vec3::splat(*radius);
                (x - e, x + e)
            }
            Shape::Convex(h) => {
                let r = Mat3::from_quat(self.q);
                let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
                for v in &h.vertices {
                    let p = r * *v;
                    lo = lo.min(p);
                    hi = hi.max(p);
                }
                (x + lo, x + hi)
            }
        }
    }
}
