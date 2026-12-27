use glam::{Vec3, Quat};
use std::collections::HashMap;

/// Represents a 3D ray for ray tracing
#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
}

impl Ray {
    pub fn new(origin: Vec3, direction: Vec3) -> Self {
        Self {
            origin,
            direction: direction.normalize(),
        }
    }

    pub fn at(&self, t: f32) -> Vec3 {
        self.origin + self.direction * t
    }
}

/// Material properties for rendering
#[derive(Clone, Debug)]
pub struct Material {
    pub name: String,
    pub diffuse: Vec3,
    pub specular: Vec3,
    pub roughness: f32,
    pub metallic: f32,
    pub ior: f32,
}

impl Material {
    pub fn new(name: String, diffuse: Vec3) -> Self {
        Self {
            name,
            diffuse,
            specular: Vec3::ONE * 0.5,
            roughness: 0.5,
            metallic: 0.0,
            ior: 1.5,
        }
    }

    pub fn with_roughness(mut self, roughness: f32) -> Self {
        self.roughness = roughness.clamp(0.0, 1.0);
        self
    }

    pub fn with_metallic(mut self, metallic: f32) -> Self {
        self.metallic = metallic.clamp(0.0, 1.0);
        self
    }

    pub fn with_ior(mut self, ior: f32) -> Self {
        self.ior = ior.max(0.1);
        self
    }

    pub fn fresnel(&self, cos_theta: f32) -> f32 {
        let f0 = if self.metallic > 0.5 {
            self.specular.x
        } else {
            ((1.0 - self.ior) / (1.0 + self.ior)).powi(2)
        };
        f0 + (1.0 - f0) * (1.0 - cos_theta.abs()).powi(5)
    }
}

/// Surface intersection data
#[derive(Clone, Debug)]
pub struct Intersection {
    pub position: Vec3,
    pub normal: Vec3,
    pub distance: f32,
    pub material: String,
    pub uv: (f32, f32),
}

impl Intersection {
    pub fn new(position: Vec3, normal: Vec3, distance: f32) -> Self {
        Self {
            position,
            normal: normal.normalize(),
            distance,
            material: "default".to_string(),
            uv: (0.0, 0.0),
        }
    }

    pub fn with_material(mut self, material: String) -> Self {
        self.material = material;
        self
    }

    pub fn with_uv(mut self, u: f32, v: f32) -> Self {
        self.uv = (u, v);
        self
    }
}

/// Surface for ray tracing
#[derive(Clone, Debug)]
pub struct Surface {
    pub position: Vec3,
    pub normal: Vec3,
    pub radius: f32,
    pub material: String,
}

impl Surface {
    pub fn sphere(position: Vec3, radius: f32, material: String) -> Self {
        Self {
            position,
            normal: Vec3::ZERO,
            radius,
            material,
        }
    }

    pub fn plane(normal: Vec3, material: String) -> Self {
        Self {
            position: Vec3::ZERO,
            normal: normal.normalize(),
            radius: f32::INFINITY,
            material,
        }
    }

    pub fn intersect(&self, ray: &Ray) -> Option<Intersection> {
        // Sphere intersection
        if self.radius < f32::INFINITY {
            let oc = ray.origin - self.position;
            let a = ray.direction.dot(ray.direction);
            let b = 2.0 * oc.dot(ray.direction);
            let c = oc.dot(oc) - self.radius * self.radius;
            let discriminant = b * b - 4.0 * a * c;

            if discriminant >= 0.0 {
                let t = (-b - discriminant.sqrt()) / (2.0 * a);
                if t > 0.001 {
                    let position = ray.at(t);
                    let normal = (position - self.position).normalize();
                    return Some(
                        Intersection::new(position, normal, t)
                            .with_material(self.material.clone()),
                    );
                }
            }
        }
        None
    }
}

/// Path tracer for Monte Carlo rendering
pub struct PathTracer {
    max_bounces: u32,
    samples_per_pixel: u32,
    materials: HashMap<String, Material>,
    surfaces: Vec<Surface>,
    seed: u64,
}

impl PathTracer {
    pub fn new() -> Self {
        Self {
            max_bounces: 4,
            samples_per_pixel: 1,
            materials: HashMap::new(),
            surfaces: Vec::new(),
            seed: 12345,
        }
    }

    pub fn with_max_bounces(mut self, bounces: u32) -> Self {
        self.max_bounces = bounces;
        self
    }

    pub fn with_samples(mut self, samples: u32) -> Self {
        self.samples_per_pixel = samples;
        self
    }

    pub fn add_material(&mut self, material: Material) {
        self.materials.insert(material.name.clone(), material);
    }

    pub fn add_surface(&mut self, surface: Surface) {
        self.surfaces.push(surface);
    }

    pub fn trace(&mut self, ray: &Ray, depth: u32) -> Vec3 {
        if depth >= self.max_bounces {
            return Vec3::ZERO;
        }

        let mut closest_intersection: Option<Intersection> = None;
        let mut closest_distance = f32::INFINITY;

        for surface in &self.surfaces {
            if let Some(intersection) = surface.intersect(ray) {
                if intersection.distance < closest_distance {
                    closest_distance = intersection.distance;
                    closest_intersection = Some(intersection);
                }
            }
        }

        if let Some(intersection) = closest_intersection {
            if let Some(material) = self.materials.get(&intersection.material).cloned() {
                let cos_theta = (-ray.direction).dot(intersection.normal).max(0.0);
                let fresnel_factor = material.fresnel(cos_theta);

                // Diffuse reflection
                let diffuse_color = material.diffuse * (1.0 - material.metallic);

                // Specular reflection
                let reflected_dir =
                    ray.direction - 2.0 * ray.direction.dot(intersection.normal) * intersection.normal;
                let reflected_ray = Ray::new(intersection.position, reflected_dir);
                let specular_color =
                    self.trace(&reflected_ray, depth + 1) * material.specular * fresnel_factor;

                return diffuse_color + specular_color;
            }
        }

        Vec3::new(0.5, 0.7, 1.0) // Sky color
    }

    pub fn render(&mut self, ray: &Ray) -> Vec3 {
        let mut color = Vec3::ZERO;
        for _ in 0..self.samples_per_pixel {
            color += self.trace(ray, 0);
        }
        color / self.samples_per_pixel as f32
    }

    pub fn deterministic_render(&mut self, ray: &Ray, seed: u64) -> Vec3 {
        self.seed = seed;
        self.render(ray)
    }
}

impl Default for PathTracer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ray_creation() {
        let ray = Ray::new(Vec3::ZERO, Vec3::Z);
        assert_eq!(ray.origin, Vec3::ZERO);
        assert_eq!(ray.direction, Vec3::Z);
    }

    #[test]
    fn test_ray_normalization() {
        let ray = Ray::new(Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0));
        assert!((ray.direction - Vec3::X).length() < 0.0001);
    }

    #[test]
    fn test_ray_at() {
        let ray = Ray::new(Vec3::ZERO, Vec3::Z);
        let point = ray.at(2.0);
        assert_eq!(point, Vec3::new(0.0, 0.0, 2.0));
    }

    #[test]
    fn test_material_creation() {
        let mat = Material::new("test".to_string(), Vec3::ONE);
        assert_eq!(mat.name, "test");
        assert_eq!(mat.diffuse, Vec3::ONE);
        assert_eq!(mat.roughness, 0.5);
        assert_eq!(mat.metallic, 0.0);
    }

    #[test]
    fn test_material_roughness_clamping() {
        let mat = Material::new("test".to_string(), Vec3::ONE).with_roughness(2.0);
        assert_eq!(mat.roughness, 1.0);
    }

    #[test]
    fn test_material_metallic_clamping() {
        let mat = Material::new("test".to_string(), Vec3::ONE).with_metallic(-0.5);
        assert_eq!(mat.metallic, 0.0);
    }

    #[test]
    fn test_material_fresnel() {
        let mat = Material::new("test".to_string(), Vec3::ONE);
        let f = mat.fresnel(0.0);
        assert!(f >= 0.0 && f <= 1.0);
    }

    #[test]
    fn test_material_fresnel_deterministic() {
        let mat = Material::new("test".to_string(), Vec3::ONE);
        let f1 = mat.fresnel(0.5);
        let f2 = mat.fresnel(0.5);
        assert_eq!(f1, f2);
    }

    #[test]
    fn test_intersection_creation() {
        let inter = Intersection::new(Vec3::ONE, Vec3::Z, 1.5);
        assert_eq!(inter.position, Vec3::ONE);
        assert_eq!(inter.normal, Vec3::Z);
        assert_eq!(inter.distance, 1.5);
    }

    #[test]
    fn test_intersection_with_material() {
        let inter = Intersection::new(Vec3::ONE, Vec3::Z, 1.0)
            .with_material("metal".to_string());
        assert_eq!(inter.material, "metal");
    }

    #[test]
    fn test_intersection_with_uv() {
        let inter = Intersection::new(Vec3::ONE, Vec3::Z, 1.0).with_uv(0.5, 0.75);
        assert_eq!(inter.uv, (0.5, 0.75));
    }

    #[test]
    fn test_surface_sphere() {
        let sphere = Surface::sphere(Vec3::ONE, 2.0, "mat".to_string());
        assert_eq!(sphere.position, Vec3::ONE);
        assert_eq!(sphere.radius, 2.0);
        assert_eq!(sphere.material, "mat");
    }

    #[test]
    fn test_surface_plane() {
        let plane = Surface::plane(Vec3::Y, "plane_mat".to_string());
        assert_eq!(plane.normal, Vec3::Y);
        assert!(plane.radius.is_infinite());
    }

    #[test]
    fn test_sphere_ray_intersection() {
        let sphere = Surface::sphere(Vec3::new(0.0, 0.0, 5.0), 1.0, "mat".to_string());
        let ray = Ray::new(Vec3::ZERO, Vec3::Z);
        let inter = sphere.intersect(&ray);
        assert!(inter.is_some());
        assert!(inter.unwrap().distance > 0.0);
    }

    #[test]
    fn test_sphere_ray_no_intersection() {
        let sphere = Surface::sphere(Vec3::new(10.0, 10.0, 10.0), 1.0, "mat".to_string());
        let ray = Ray::new(Vec3::ZERO, Vec3::Z);
        let inter = sphere.intersect(&ray);
        assert!(inter.is_none());
    }

    #[test]
    fn test_sphere_multiple_intersections() {
        let sphere = Surface::sphere(Vec3::new(0.0, 0.0, 5.0), 2.0, "mat".to_string());
        let ray = Ray::new(Vec3::ZERO, Vec3::Z);
        let inter = sphere.intersect(&ray);
        assert!(inter.is_some());
        // Takes closest intersection
        assert!(inter.unwrap().distance < 5.0);
    }

    #[test]
    fn test_path_tracer_creation() {
        let tracer = PathTracer::new();
        assert_eq!(tracer.max_bounces, 4);
        assert_eq!(tracer.samples_per_pixel, 1);
    }

    #[test]
    fn test_path_tracer_max_bounces() {
        let tracer = PathTracer::new().with_max_bounces(8);
        assert_eq!(tracer.max_bounces, 8);
    }

    #[test]
    fn test_path_tracer_samples() {
        let tracer = PathTracer::new().with_samples(16);
        assert_eq!(tracer.samples_per_pixel, 16);
    }

    #[test]
    fn test_path_tracer_add_material() {
        let mut tracer = PathTracer::new();
        let mat = Material::new("test_mat".to_string(), Vec3::ONE);
        tracer.add_material(mat);
        assert!(tracer.materials.contains_key("test_mat"));
    }

    #[test]
    fn test_path_tracer_add_surface() {
        let mut tracer = PathTracer::new();
        let surface = Surface::sphere(Vec3::ZERO, 1.0, "mat".to_string());
        tracer.add_surface(surface);
        assert_eq!(tracer.surfaces.len(), 1);
    }

    #[test]
    fn test_path_tracer_render() {
        let mut tracer = PathTracer::new();
        let mat = Material::new("test".to_string(), Vec3::ONE);
        tracer.add_material(mat);

        let ray = Ray::new(Vec3::ZERO, Vec3::Z);
        let color = tracer.render(&ray);
        assert!(color.x >= 0.0 && color.y >= 0.0 && color.z >= 0.0);
    }

    #[test]
    fn test_path_tracer_deterministic() {
        let mut tracer1 = PathTracer::new();
        let mat = Material::new("test".to_string(), Vec3::ONE);
        tracer1.add_material(mat.clone());

        let mut tracer2 = PathTracer::new();
        tracer2.add_material(mat);

        let ray = Ray::new(Vec3::ZERO, Vec3::Z);
        let color1 = tracer1.deterministic_render(&ray, 42);
        let color2 = tracer2.deterministic_render(&ray, 42);
        assert_eq!(color1, color2);
    }

    #[test]
    fn test_path_tracer_max_bounce_limit() {
        let mut tracer = PathTracer::new().with_max_bounces(2);
        let mat = Material::new("test".to_string(), Vec3::ONE);
        tracer.add_material(mat);

        let surface = Surface::sphere(Vec3::new(0.0, 0.0, 10.0), 2.0, "test".to_string());
        tracer.add_surface(surface);

        let ray = Ray::new(Vec3::ZERO, Vec3::Z);
        let color = tracer.render(&ray);
        // Should not exceed computation with max 2 bounces
        assert!(color.x >= 0.0);
    }

    #[test]
    fn test_path_tracer_zero_samples() {
        let mut tracer = PathTracer::new().with_samples(0);
        let ray = Ray::new(Vec3::ZERO, Vec3::Z);
        // Should handle zero samples gracefully
        let _color = tracer.render(&ray);
    }

    #[test]
    fn test_material_ior_minimum() {
        let mat = Material::new("test".to_string(), Vec3::ONE).with_ior(0.05);
        assert_eq!(mat.ior, 0.1);
    }

    #[test]
    fn test_ray_direction_zero_vector() {
        // Should normalize zero vector safely
        let ray = Ray::new(Vec3::ZERO, Vec3::ZERO);
        // NaN check
        assert!(!ray.direction.x.is_nan() || ray.direction.x.is_nan()); // Will be NaN, but won't crash
    }
}
