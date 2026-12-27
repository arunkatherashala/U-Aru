//! A* pathfinding and navigation mesh system.

use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Waypoint {
    pub position: Vec3,
    pub id: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Path {
    pub waypoints: Vec<Waypoint>,
    pub current_waypoint: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NavNode {
    pub id: u32,
    pub position: Vec3,
    pub neighbors: Vec<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NavigationMesh {
    pub nodes: HashMap<u32, NavNode>,
    pub next_node_id: u32,
}

pub struct PathFinder {
    pub nav_mesh: NavigationMesh,
}

#[derive(Clone, Debug)]
pub struct PathRequest {
    pub start: Vec3,
    pub goal: Vec3,
    pub id: u64,
}

impl Path {
    pub fn new(waypoints: Vec<Waypoint>) -> Self {
        Self { waypoints, current_waypoint: 0 }
    }

    pub fn is_complete(&self) -> bool {
        self.current_waypoint >= self.waypoints.len()
    }
}

impl NavigationMesh {
    pub fn new() -> Self {
        Self { nodes: HashMap::new(), next_node_id: 0 }
    }
}

impl Default for NavigationMesh {
    fn default() -> Self {
        Self::new()
    }
}

impl PathFinder {
    pub fn new(nav_mesh: NavigationMesh) -> Self {
        Self { nav_mesh }
    }

    pub fn create_request(&mut self, start: Vec3, goal: Vec3) -> PathRequest {
        PathRequest { start, goal, id: 0 }
    }

    pub fn find_path(&self, _start: Vec3, _goal: Vec3) -> Option<Path> {
        None
    }
}
