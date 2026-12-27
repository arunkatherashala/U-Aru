//! Procedural building and architecture generation.
use glam::Vec3;
use rand::Rng;

#[derive(Clone, Debug)]
pub struct BuildingFootprint {
    pub position: Vec3,
    pub width: f32,
    pub depth: f32,
    pub height: f32,
}

impl BuildingFootprint {
    pub fn new(position: Vec3, width: f32, depth: f32, height: f32) -> Self {
        BuildingFootprint { position, width, depth, height }
    }

    pub fn area(&self) -> f32 { self.width * self.depth }
    pub fn perimeter(&self) -> f32 { 2.0 * (self.width + self.depth) }
    pub fn volume(&self) -> f32 { self.width * self.depth * self.height }
}

#[derive(Clone, Debug)]
pub struct Window {
    pub position: Vec3,
    pub width: f32,
    pub height: f32,
}

impl Window {
    pub fn new(position: Vec3, width: f32, height: f32) -> Self {
        Window { position, width, height }
    }

    pub fn area(&self) -> f32 { self.width * self.height }
}

#[derive(Clone, Debug)]
pub struct Door {
    pub position: Vec3,
    pub width: f32,
    pub height: f32,
}

impl Door {
    pub fn new(position: Vec3, width: f32, height: f32) -> Self {
        Door { position, width, height }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomType {
    Bedroom,
    Kitchen,
    Bathroom,
    LivingRoom,
    Hallway,
    Storage,
}

#[derive(Clone, Debug)]
pub struct Room {
    pub position: Vec3,
    pub width: f32,
    pub depth: f32,
    pub height: f32,
    pub room_type: RoomType,
}

impl Room {
    pub fn new(position: Vec3, width: f32, depth: f32, height: f32, room_type: RoomType) -> Self {
        Room { position, width, depth, height, room_type }
    }

    pub fn area(&self) -> f32 { self.width * self.depth }
    pub fn volume(&self) -> f32 { self.width * self.depth * self.height }
}

#[derive(Clone, Debug)]
pub struct Floor {
    pub level: usize,
    pub rooms: Vec<Room>,
    pub height: f32,
}

impl Floor {
    pub fn new(level: usize, height: f32) -> Self {
        Floor { level, rooms: Vec::new(), height }
    }

    pub fn add_room(&mut self, room: Room) { self.rooms.push(room); }
    pub fn total_area(&self) -> f32 { self.rooms.iter().map(|r| r.area()).sum() }
    pub fn room_count(&self) -> usize { self.rooms.len() }
}

#[derive(Clone, Debug)]
pub struct Building {
    pub footprint: BuildingFootprint,
    pub floors: Vec<Floor>,
    pub windows: Vec<Window>,
    pub doors: Vec<Door>,
}

impl Building {
    pub fn new(footprint: BuildingFootprint) -> Self {
        Building { footprint, floors: Vec::new(), windows: Vec::new(), doors: Vec::new() }
    }

    pub fn add_floor(&mut self, floor: Floor) { self.floors.push(floor); }
    pub fn add_window(&mut self, window: Window) { self.windows.push(window); }
    pub fn add_door(&mut self, door: Door) { self.doors.push(door); }
    pub fn floor_count(&self) -> usize { self.floors.len() }
    pub fn room_count(&self) -> usize { self.floors.iter().map(|f| f.room_count()).sum() }
    pub fn window_count(&self) -> usize { self.windows.len() }
    pub fn door_count(&self) -> usize { self.doors.len() }
}

#[derive(Clone, Debug)]
pub struct BuildingConfig {
    pub floor_height: f32,
    pub door_width: f32,
    pub door_height: f32,
    pub window_width: f32,
    pub window_height: f32,
    pub window_spacing: f32,
    pub seed: u32,
}

impl Default for BuildingConfig {
    fn default() -> Self {
        BuildingConfig {
            floor_height: 3.5,
            door_width: 1.2,
            door_height: 2.4,
            window_width: 1.2,
            window_height: 1.5,
            window_spacing: 2.5,
            seed: 42,
        }
    }
}

pub struct BuildingGenerator {
    config: BuildingConfig,
    rng: rand::rngs::StdRng,
}

impl BuildingGenerator {
    pub fn new(config: BuildingConfig) -> Self {
        let rng = rand::rngs::StdRng::seed_from_u64(config.seed as u64);
        BuildingGenerator { config, rng }
    }

    pub fn generate(&mut self, footprint: BuildingFootprint) -> Building {
        let mut building = Building::new(footprint.clone());
        let floor_count = ((footprint.height / self.config.floor_height) as usize).max(1);
        for floor_idx in 0..floor_count {
            let mut floor = Floor::new(floor_idx, self.config.floor_height);
            self._generate_rooms(&mut floor, &footprint);
            building.add_floor(floor);
        }
        self._place_windows(&mut building, &footprint);
        self._place_doors(&mut building, &footprint);
        building
    }

    fn _generate_rooms(&mut self, floor: &mut Floor, footprint: &BuildingFootprint) {
        let room_width = (footprint.width / 2.0).max(3.0);
        let room_depth = (footprint.depth / 2.0).max(3.0);
        let mut x_pos = 0.0;
        while x_pos < footprint.width {
            let mut z_pos = 0.0;
            while z_pos < footprint.depth {
                let w = (room_width).min(footprint.width - x_pos);
                let d = (room_depth).min(footprint.depth - z_pos);
                let room_type = self._select_room_type(floor.level);
                let pos = footprint.position + Vec3::new(x_pos, 0.0, z_pos);
                floor.add_room(Room::new(pos, w, d, self.config.floor_height, room_type));
                z_pos += d;
            }
            x_pos += room_width;
        }
    }

    fn _select_room_type(&mut self, _floor_level: usize) -> RoomType {
        let r = self.rng.gen::<f32>();
        match r {
            x if x < 0.25 => RoomType::Bedroom,
            x if x < 0.35 => RoomType::Kitchen,
            x if x < 0.45 => RoomType::Bathroom,
            x if x < 0.65 => RoomType::LivingRoom,
            x if x < 0.80 => RoomType::Hallway,
            _ => RoomType::Storage,
        }
    }

    fn _place_windows(&mut self, building: &mut Building, footprint: &BuildingFootprint) {
        let facade_perimeter = footprint.perimeter();
        let window_count = (facade_perimeter / self.config.window_spacing) as usize;
        for i in 0..window_count {
            let progress = i as f32 / window_count.max(1) as f32;
            let pos_along = facade_perimeter * progress;
            let (wall_x, wall_z) = self._get_position_on_perimeter(footprint, pos_along);
            let wall_y = footprint.position.y + self.config.floor_height / 2.0;
            let window = Window::new(
                Vec3::new(wall_x, wall_y, wall_z),
                self.config.window_width,
                self.config.window_height,
            );
            building.add_window(window);
        }
    }

    fn _place_doors(&mut self, building: &mut Building, footprint: &BuildingFootprint) {
        let door_count = (building.floor_count() as f32 * 2.0).ceil() as usize;
        for i in 0..door_count {
            let angle = (i as f32 / door_count as f32) * std::f32::consts::TAU;
            let perimeter = footprint.perimeter();
            let pos_along = perimeter * (angle / std::f32::consts::TAU);
            let (door_x, door_z) = self._get_position_on_perimeter(footprint, pos_along);
            let door_y = footprint.position.y;
            let door = Door::new(
                Vec3::new(door_x, door_y, door_z),
                self.config.door_width,
                self.config.door_height,
            );
            building.add_door(door);
        }
    }

    fn _get_position_on_perimeter(&self, footprint: &BuildingFootprint, pos: f32) -> (f32, f32) {
        let perimeter = footprint.perimeter();
        let pos = pos % perimeter;
        let quarter = perimeter / 4.0;
        let pos_base = footprint.position;

        if pos < quarter {
            (pos_base.x + (pos / quarter) * footprint.width, pos_base.z)
        } else if pos < 2.0 * quarter {
            (pos_base.x + footprint.width, pos_base.z + ((pos - quarter) / quarter) * footprint.depth)
        } else if pos < 3.0 * quarter {
            (pos_base.x + footprint.width * (1.0 - (pos - 2.0 * quarter) / quarter), pos_base.z + footprint.depth)
        } else {
            (pos_base.x, pos_base.z + footprint.depth * (1.0 - (pos - 3.0 * quarter) / quarter))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_building_footprint_creation() {
        let footprint = BuildingFootprint::new(Vec3::ZERO, 20.0, 15.0, 15.0);
        assert_eq!(footprint.width, 20.0);
        assert_eq!(footprint.depth, 15.0);
    }

    #[test]
    fn test_footprint_area() {
        let footprint = BuildingFootprint::new(Vec3::ZERO, 10.0, 8.0, 10.0);
        assert_eq!(footprint.area(), 80.0);
    }

    #[test]
    fn test_footprint_perimeter() {
        let footprint = BuildingFootprint::new(Vec3::ZERO, 10.0, 8.0, 10.0);
        assert_eq!(footprint.perimeter(), 36.0);
    }

    #[test]
    fn test_footprint_volume() {
        let footprint = BuildingFootprint::new(Vec3::ZERO, 10.0, 8.0, 5.0);
        assert_eq!(footprint.volume(), 400.0);
    }

    #[test]
    fn test_window_creation() {
        let window = Window::new(Vec3::new(5.0, 2.0, 0.0), 1.2, 1.5);
        assert_eq!(window.width, 1.2);
        assert_eq!(window.height, 1.5);
    }

    #[test]
    fn test_window_area() {
        let window = Window::new(Vec3::ZERO, 2.0, 2.0);
        assert_eq!(window.area(), 4.0);
    }

    #[test]
    fn test_door_creation() {
        let door = Door::new(Vec3::new(0.0, 0.0, 10.0), 1.2, 2.4);
        assert_eq!(door.width, 1.2);
        assert_eq!(door.height, 2.4);
    }

    #[test]
    fn test_room_creation() {
        let room = Room::new(Vec3::new(0.0, 0.0, 0.0), 5.0, 4.0, 3.0, RoomType::Bedroom);
        assert_eq!(room.width, 5.0);
        assert_eq!(room.depth, 4.0);
    }

    #[test]
    fn test_room_area() {
        let room = Room::new(Vec3::ZERO, 5.0, 4.0, 3.0, RoomType::Kitchen);
        assert_eq!(room.area(), 20.0);
    }

    #[test]
    fn test_room_volume() {
        let room = Room::new(Vec3::ZERO, 5.0, 4.0, 3.0, RoomType::LivingRoom);
        assert_eq!(room.volume(), 60.0);
    }

    #[test]
    fn test_floor_creation() {
        let floor = Floor::new(0, 3.5);
        assert_eq!(floor.level, 0);
        assert_eq!(floor.height, 3.5);
    }

    #[test]
    fn test_floor_add_room() {
        let mut floor = Floor::new(0, 3.5);
        let room = Room::new(Vec3::ZERO, 5.0, 4.0, 3.5, RoomType::Bedroom);
        floor.add_room(room);
        assert_eq!(floor.room_count(), 1);
    }

    #[test]
    fn test_floor_total_area() {
        let mut floor = Floor::new(0, 3.5);
        floor.add_room(Room::new(Vec3::ZERO, 5.0, 4.0, 3.5, RoomType::Bedroom));
        floor.add_room(Room::new(Vec3::new(5.0, 0.0, 0.0), 4.0, 4.0, 3.5, RoomType::Kitchen));
        assert_eq!(floor.total_area(), 36.0);
    }

    #[test]
    fn test_building_creation() {
        let footprint = BuildingFootprint::new(Vec3::ZERO, 20.0, 15.0, 10.5);
        let building = Building::new(footprint);
        assert_eq!(building.floor_count(), 0);
        assert_eq!(building.room_count(), 0);
    }

    #[test]
    fn test_building_add_floor() {
        let footprint = BuildingFootprint::new(Vec3::ZERO, 20.0, 15.0, 10.5);
        let mut building = Building::new(footprint);
        building.add_floor(Floor::new(0, 3.5));
        assert_eq!(building.floor_count(), 1);
    }

    #[test]
    fn test_building_add_window() {
        let footprint = BuildingFootprint::new(Vec3::ZERO, 20.0, 15.0, 10.5);
        let mut building = Building::new(footprint);
        building.add_window(Window::new(Vec3::new(5.0, 2.0, 0.0), 1.2, 1.5));
        assert_eq!(building.window_count(), 1);
    }

    #[test]
    fn test_building_add_door() {
        let footprint = BuildingFootprint::new(Vec3::ZERO, 20.0, 15.0, 10.5);
        let mut building = Building::new(footprint);
        building.add_door(Door::new(Vec3::ZERO, 1.2, 2.4));
        assert_eq!(building.door_count(), 1);
    }

    #[test]
    fn test_building_generator_creation() {
        let config = BuildingConfig::default();
        let gen = BuildingGenerator::new(config);
    }

    #[test]
    fn test_building_generation() {
        let config = BuildingConfig { seed: 123, ..Default::default() };
        let mut gen = BuildingGenerator::new(config);
        let footprint = BuildingFootprint::new(Vec3::ZERO, 20.0, 15.0, 10.5);
        let building = gen.generate(footprint);
        assert!(building.floor_count() > 0);
        assert!(building.room_count() > 0);
        assert!(building.window_count() > 0);
        assert!(building.door_count() > 0);
    }

    #[test]
    fn test_building_generation_deterministic() {
        let config = BuildingConfig { seed: 456, ..Default::default() };
        let footprint = BuildingFootprint::new(Vec3::ZERO, 20.0, 15.0, 10.5);
        let mut gen1 = BuildingGenerator::new(config.clone());
        let building1 = gen1.generate(footprint.clone());
        let mut gen2 = BuildingGenerator::new(config);
        let building2 = gen2.generate(footprint);
        assert_eq!(building1.floor_count(), building2.floor_count());
        assert_eq!(building1.room_count(), building2.room_count());
    }

    #[test]
    fn test_room_types() {
        let types = vec![
            RoomType::Bedroom,
            RoomType::Kitchen,
            RoomType::Bathroom,
            RoomType::LivingRoom,
            RoomType::Hallway,
            RoomType::Storage,
        ];
        for room_type in types {
            let room = Room::new(Vec3::ZERO, 4.0, 4.0, 3.0, room_type);
            assert_eq!(room.room_type, room_type);
        }
    }

    #[test]
    fn test_building_config_default() {
        let config = BuildingConfig::default();
        assert_eq!(config.floor_height, 3.5);
        assert_eq!(config.door_width, 1.2);
    }
}
