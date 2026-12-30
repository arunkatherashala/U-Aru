//! K Studios Phase 1 — Kore Core foundation (items 121-130).
//! Scene graph, ECS, job system, memory manager, serialization,
//! dependency manager, node/shader graph, procedural geometry API.
//! Deterministic, dependency-free; GPU backend plugs in later behind
//! the same contracts (honest: no GPU device in this VM).

use std::collections::{HashMap, HashSet};
use crate::math::{Mat4, Vec3};
use crate::scene::{Mesh, Transform};

// ---------- 121 Scene Graph ----------
#[derive(Clone, Debug)]
pub struct SgNode { pub name: String, pub parent: Option<usize>,
    pub children: Vec<usize>, pub local: Transform, pub visible: bool, pub tag: String }
#[derive(Clone, Debug, Default)]
pub struct SceneGraph { pub nodes: Vec<SgNode> }
impl SceneGraph {
    pub fn new() -> Self { let mut g = Self::default();
        g.add("Root", None, Transform::default()); g }
    pub fn add(&mut self, name: &str, parent: Option<usize>, local: Transform) -> usize {
        let id = self.nodes.len();
        self.nodes.push(SgNode { name: name.into(), parent, children: vec![],
            local, visible: true, tag: String::new() });
        if let Some(p) = parent { self.nodes[p].children.push(id); }
        id }
    pub fn find(&self, name: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.name == name) }
    pub fn reparent(&mut self, id: usize, new_parent: usize) -> Result<(), String> {
        if id == 0 { return Err("cannot reparent Root".into()); }
        // cycle check: new_parent must not be id or its descendant
        let mut cur = Some(new_parent);
        while let Some(c) = cur { if c == id { return Err("cycle".into()); }
            cur = self.nodes[c].parent; }
        if let Some(old) = self.nodes[id].parent {
            self.nodes[old].children.retain(|&c| c != id); }
        self.nodes[id].parent = Some(new_parent);
        self.nodes[new_parent].children.push(id); Ok(()) }
    pub fn world_matrix(&self, id: usize) -> Mat4 {
        let mut chain = vec![]; let mut cur = Some(id);
        while let Some(c) = cur { chain.push(c); cur = self.nodes[c].parent; }
        let mut m = Mat4::IDENTITY;
        for &c in chain.iter().rev() { m = m * self.nodes[c].local.matrix(); }
        m }
    pub fn world_position(&self, id: usize) -> Vec3 {
        self.world_matrix(id).transform_point(Vec3::ZERO) }
    pub fn effectively_visible(&self, id: usize) -> bool {
        let mut cur = Some(id);
        while let Some(c) = cur { if !self.nodes[c].visible { return false; }
            cur = self.nodes[c].parent; } true }
    /// Depth-first traversal order (parents before children).
    pub fn traversal(&self) -> Vec<usize> {
        let mut out = vec![]; let mut stack = vec![0usize];
        while let Some(id) = stack.pop() { out.push(id);
            for &c in self.nodes[id].children.iter().rev() { stack.push(c); } }
        out }
    pub fn validate(&self) -> Vec<String> {
        let mut errs = vec![];
        for (i, n) in self.nodes.iter().enumerate() {
            if let Some(p) = n.parent {
                if p >= self.nodes.len() { errs.push(format!("{i} bad parent")); }
                else if !self.nodes[p].children.contains(&i) {
                    errs.push(format!("{i} not in parent children")); } }
            for &c in &n.children { if self.nodes[c].parent != Some(i) {
                errs.push(format!("child {c} parent mismatch")); } } }
        errs }
}

// ---------- 122 ECS ----------
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Entity { pub id: u32, pub generation: u32 }
#[derive(Default)]
pub struct Ecs {
    generations: Vec<u32>, alive: Vec<bool>, free: Vec<u32>,
    pub names: HashMap<u32, String>,
    pub positions: HashMap<u32, Vec3>,
    pub velocities: HashMap<u32, Vec3>,
    pub tags: HashMap<u32, String>,
}
impl Ecs {
    pub fn spawn(&mut self, name: &str, pos: Vec3, vel: Vec3) -> Entity {
        let id = if let Some(id) = self.free.pop() { id } else {
            self.generations.push(0); self.alive.push(false);
            (self.generations.len() - 1) as u32 };
        self.alive[id as usize] = true;
        self.names.insert(id, name.into());
        self.positions.insert(id, pos); self.velocities.insert(id, vel);
        Entity { id, generation: self.generations[id as usize] } }
    pub fn is_alive(&self, e: Entity) -> bool {
        (e.id as usize) < self.alive.len() && self.alive[e.id as usize]
            && self.generations[e.id as usize] == e.generation }
    pub fn despawn(&mut self, e: Entity) -> bool {
        if !self.is_alive(e) { return false; }
        self.alive[e.id as usize] = false;
        self.generations[e.id as usize] += 1; // stale handles invalid
        self.names.remove(&e.id); self.positions.remove(&e.id);
        self.velocities.remove(&e.id); self.tags.remove(&e.id);
        self.free.push(e.id); true }
    pub fn count(&self) -> usize { self.alive.iter().filter(|&&a| a).count() }
    /// System: integrate positions by velocity (deterministic order).
    pub fn integrate(&mut self, dt: f32) {
        let mut ids: Vec<u32> = self.positions.keys().copied().collect();
        ids.sort_unstable();
        for id in ids { if let (Some(p), Some(v)) =
            (self.positions.get(&id).copied(), self.velocities.get(&id).copied()) {
            self.positions.insert(id, p + v * dt); } } }
    pub fn query_tag(&self, tag: &str) -> Vec<u32> {
        let mut v: Vec<u32> = self.tags.iter()
            .filter(|(_, t)| t.as_str() == tag).map(|(id, _)| *id).collect();
        v.sort_unstable(); v }
}

// ---------- 125 Job System ----------
/// Parallel map over chunks with scoped threads; result order preserved.
pub fn parallel_map<T: Send + Sync, R: Send>(items: &[T], workers: usize,
        f: impl Fn(&T) -> R + Send + Sync) -> Vec<R> {
    let workers = workers.max(1).min(items.len().max(1));
    if workers == 1 || items.len() < 2 { return items.iter().map(&f).collect(); }
    let chunk = items.len().div_ceil(workers);
    let f = &f;
    std::thread::scope(|s| {
        let handles: Vec<_> = items.chunks(chunk)
            .map(|c| s.spawn(move || c.iter().map(f).collect::<Vec<_>>())).collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect() }) }
/// DAG schedule: returns execution levels (jobs in a level are parallel).
pub fn schedule_levels(deps: &[Vec<usize>]) -> Result<Vec<Vec<usize>>, String> {
    let n = deps.len(); let mut done = vec![false; n]; let mut levels = vec![];
    while done.iter().any(|d| !d) {
        let level: Vec<usize> = (0..n).filter(|&i| !done[i]
            && deps[i].iter().all(|&d| d < n && done[d])).collect();
        if level.is_empty() { return Err("job cycle or bad dep".into()); }
        for &i in &level { done[i] = true; } levels.push(level); }
    Ok(levels) }

// ---------- 124 Memory Manager ----------
#[derive(Clone, Debug)]
pub struct Alloc { pub label: String, pub bytes: usize, pub last_used: u64, pub pinned: bool }
#[derive(Debug)]
pub struct MemoryManager { pub budget: usize, pub allocs: HashMap<String, Alloc>,
    clock: u64, pub evictions: usize }
impl MemoryManager {
    pub fn new(budget: usize) -> Self { Self { budget, allocs: HashMap::new(),
        clock: 0, evictions: 0 } }
    pub fn used(&self) -> usize { self.allocs.values().map(|a| a.bytes).sum() }
    pub fn allocate(&mut self, label: &str, bytes: usize, pinned: bool) -> Result<(), String> {
        if bytes > self.budget { return Err("alloc larger than budget".into()); }
        self.clock += 1;
        if let Some(a) = self.allocs.get_mut(label) {
            a.bytes = bytes; a.last_used = self.clock; a.pinned = pinned; }
        else { self.allocs.insert(label.into(), Alloc { label: label.into(),
            bytes, last_used: self.clock, pinned }); }
        // evict LRU unpinned (never the just-allocated) until within budget
        while self.used() > self.budget {
            let victim = self.allocs.values()
                .filter(|a| !a.pinned && a.label != label)
                .min_by_key(|a| a.last_used).map(|a| a.label.clone());
            match victim { Some(v) => { self.allocs.remove(&v); self.evictions += 1; }
                None => return Err("budget exceeded, all pinned".into()) } }
        Ok(()) }
    pub fn touch(&mut self, label: &str) { self.clock += 1;
        if let Some(a) = self.allocs.get_mut(label) { a.last_used = self.clock; } }
    pub fn free(&mut self, label: &str) -> bool { self.allocs.remove(label).is_some() }
}

// ---------- 129 Serialization + .kstudio project ----------
pub fn checksum(data: &str) -> u64 { // FNV-1a
    let mut h: u64 = 0xcbf29ce484222325;
    for b in data.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); } h }
pub const SCENE_FORMAT_VERSION: u32 = 1;
pub fn serialize_scene(g: &SceneGraph) -> String {
    let mut body = format!("KSTUDIO_SCENE v{}\n", SCENE_FORMAT_VERSION);
    for (i, n) in g.nodes.iter().enumerate() {
        let p = n.local.position;
        body += &format!("node {i} parent={} name={} pos={:.4},{:.4},{:.4} visible={} tag={}\n",
            n.parent.map(|x| x as i64).unwrap_or(-1), n.name.replace(' ', "_"),
            p.x, p.y, p.z, n.visible as u8, n.tag); }
    format!("{body}checksum {:016x}\n", checksum(&body)) }
pub fn deserialize_scene(text: &str) -> Result<SceneGraph, String> {
    let (body, tail) = text.rsplit_once("checksum ")
        .ok_or("missing checksum")?;
    let want: u64 = u64::from_str_radix(tail.trim(), 16).map_err(|_| "bad checksum")?;
    if checksum(body) != want { return Err("checksum mismatch (corrupt)".into()); }
    let mut lines = body.lines();
    let head = lines.next().ok_or("empty")?;
    let ver: u32 = head.strip_prefix("KSTUDIO_SCENE v").and_then(|v| v.parse().ok())
        .ok_or("bad header")?;
    if ver > SCENE_FORMAT_VERSION { return Err(format!("version {ver} too new")); }
    let mut g = SceneGraph::default();
    for line in lines { if line.is_empty() { continue; }
        let get = |k: &str| line.split_whitespace().find_map(|t| t.strip_prefix(k));
        let parent: i64 = get("parent=").and_then(|v| v.parse().ok()).ok_or("parent")?;
        let name = get("name=").ok_or("name")?.replace('_', " ");
        let pos: Vec<f32> = get("pos=").ok_or("pos")?.split(',')
            .map(|v| v.parse().unwrap_or(0.)).collect();
        let id = g.add(&name, if parent < 0 { None } else { Some(parent as usize) },
            Transform::at(Vec3::new(pos[0], pos[1], pos[2])));
        g.nodes[id].visible = get("visible=") != Some("0");
        g.nodes[id].tag = get("tag=").unwrap_or("").into(); }
    if g.nodes.is_empty() { return Err("no nodes".into()); }
    Ok(g) }
/// Unified .kstudio project folders (one project, all studios).
pub const KSTUDIO_FOLDERS: &[&str] = &["story","storyboard","characters",
    "environments","animations","materials","textures","vfx","audio",
    "cameras","shots","renders","composites","exports"];
pub fn project_manifest(name: &str) -> String {
    let mut s = format!("{{\"project\":\"{name}\",\"format\":\"kstudio\",\"version\":1,\"folders\":[");
    s += &KSTUDIO_FOLDERS.iter().map(|f| format!("\"{f}\""))
        .collect::<Vec<_>>().join(",");
    s + "]}" }

// ---------- 130 Dependency Manager ----------
#[derive(Default)]
pub struct DependencyManager { pub deps: HashMap<String, Vec<String>>,
    pub dirty: HashSet<String> }
impl DependencyManager {
    pub fn add(&mut self, asset: &str, depends_on: &[&str]) {
        self.deps.insert(asset.into(),
            depends_on.iter().map(|s| s.to_string()).collect()); }
    pub fn topo_order(&self) -> Result<Vec<String>, String> {
        let mut names: Vec<String> = self.deps.keys().cloned().collect();
        names.sort(); let idx: HashMap<&str, usize> =
            names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
        let deps: Vec<Vec<usize>> = names.iter().map(|n| self.deps[n].iter()
            .filter_map(|d| idx.get(d.as_str()).copied()).collect()).collect();
        Ok(schedule_levels(&deps)?.into_iter().flatten()
            .map(|i| names[i].clone()).collect()) }
    /// Mark asset changed; all transitive dependents become dirty.
    pub fn mark_changed(&mut self, asset: &str) -> usize {
        let mut queue = vec![asset.to_string()]; let mut seen = HashSet::new();
        while let Some(cur) = queue.pop() {
            for (a, ds) in &self.deps { if ds.contains(&cur) && seen.insert(a.clone()) {
                queue.push(a.clone()); } } }
        self.dirty.extend(seen.iter().cloned()); seen.len() }
}

// ---------- 127 Node Graph + 126 Shader Graph ----------
#[derive(Clone, Debug)]
pub struct GraphNode { pub kind: String, pub inputs: Vec<usize>, pub value: f32 }
#[derive(Default)]
pub struct NodeGraph { pub nodes: Vec<GraphNode> }
impl NodeGraph {
    pub fn add(&mut self, kind: &str, inputs: Vec<usize>, value: f32) -> usize {
        self.nodes.push(GraphNode { kind: kind.into(), inputs, value });
        self.nodes.len() - 1 }
    pub fn evaluate(&self, id: usize) -> Result<f32, String> {
        self.eval(id, &mut HashSet::new()) }
    fn eval(&self, id: usize, visiting: &mut HashSet<usize>) -> Result<f32, String> {
        if !visiting.insert(id) { return Err("graph cycle".into()); }
        let n = self.nodes.get(id).ok_or("bad node")?;
        let ins: Vec<f32> = n.inputs.iter()
            .map(|&i| self.eval(i, visiting)).collect::<Result<_, _>>()?;
        visiting.remove(&id);
        Ok(match n.kind.as_str() {
            "const" => n.value,
            "add" => ins.iter().sum::<f32>() + n.value,
            "mul" => ins.iter().product::<f32>() * if n.value == 0. { 1. } else { n.value },
            "mix" if ins.len() >= 3 => ins[0] * (1. - ins[2].clamp(0., 1.))
                + ins[1] * ins[2].clamp(0., 1.),
            "clamp" => ins.first().copied().unwrap_or(0.).clamp(0., 1.),
            other => return Err(format!("unknown node {other}")), }) }
    /// Shader graph -> WGSL fragment expression (GPU backend compiles later).
    pub fn to_wgsl(&self, id: usize) -> Result<String, String> {
        self.wgsl(id, &mut HashSet::new()) }
    fn wgsl(&self, id: usize, visiting: &mut HashSet<usize>) -> Result<String, String> {
        if !visiting.insert(id) { return Err("graph cycle".into()); }
        let n = self.nodes.get(id).ok_or("bad node")?.clone();
        let ins: Vec<String> = n.inputs.iter()
            .map(|&i| self.wgsl(i, visiting)).collect::<Result<_, _>>()?;
        visiting.remove(&id);
        Ok(match n.kind.as_str() {
            "const" => format!("{:.4}", n.value),
            "add" => format!("({})", ins.join(" + ")),
            "mul" => format!("({})", ins.join(" * ")),
            "mix" if ins.len() >= 3 => format!("mix({}, {}, {})", ins[0], ins[1], ins[2]),
            "clamp" => format!("clamp({}, 0.0, 1.0)", ins.first().cloned().unwrap_or("0.0".into())),
            "uv" => "in.uv".into(),
            "normal" => "normalize(in.normal)".into(),
            other => return Err(format!("unknown shader node {other}")), }) }
}

// ---------- 128 Procedural Geometry API ----------
pub fn grid_mesh(nx: usize, nz: usize, size: f32, height: impl Fn(f32, f32) -> f32) -> Mesh {
    let mut m = Mesh::default();
    for j in 0..=nz { for i in 0..=nx {
        let x = (i as f32 / nx.max(1) as f32 - 0.5) * size;
        let z = (j as f32 / nz.max(1) as f32 - 0.5) * size;
        m.positions.push(Vec3::new(x, height(x, z), z));
        m.normals.push(Vec3::new(0., 1., 0.));
        m.uvs.push([i as f32 / nx.max(1) as f32, j as f32 / nz.max(1) as f32]); } }
    let w = nx + 1;
    for j in 0..nz { for i in 0..nx {
        let a = (j * w + i) as u32; let b = a + 1; let c = a + w as u32; let d = c + 1;
        m.indices.extend([[a, c, b], [b, c, d]]); } }
    m.recompute_smooth_normals(); m }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn scene_graph_world_and_cycle() {
        let mut g = SceneGraph::new();
        let a = g.add("Castle", Some(0), Transform::at(Vec3::new(10., 0., 0.)));
        let b = g.add("Tower", Some(a), Transform::at(Vec3::new(0., 5., 0.)));
        assert_eq!(g.world_position(b), Vec3::new(10., 5., 0.));
        assert!(g.reparent(a, b).is_err(), "cycle rejected");
        g.nodes[a].visible = false;
        assert!(!g.effectively_visible(b), "visibility inherits");
        assert_eq!(g.traversal()[0], 0); assert!(g.validate().is_empty()); }
    #[test] fn ecs_generational_and_integrate() {
        let mut ecs = Ecs::default();
        let e = ecs.spawn("Hero", Vec3::ZERO, Vec3::new(2., 0., 0.));
        ecs.tags.insert(e.id, "hero".into());
        ecs.integrate(0.5);
        assert_eq!(ecs.positions[&e.id].x, 1.0);
        assert!(ecs.despawn(e)); assert!(!ecs.is_alive(e), "stale handle dead");
        let e2 = ecs.spawn("Villain", Vec3::ZERO, Vec3::ZERO);
        assert_eq!(e2.id, e.id); assert_ne!(e2.generation, e.generation);
        assert_eq!(ecs.count(), 1); }
    #[test] fn jobs_parallel_and_levels() {
        let items: Vec<i32> = (0..100).collect();
        let out = parallel_map(&items, 4, |x| x * x);
        assert_eq!(out[99], 9801); assert_eq!(out.len(), 100);
        let levels = schedule_levels(&[vec![], vec![0], vec![0], vec![1, 2]]).unwrap();
        assert_eq!(levels.len(), 3); assert_eq!(levels[1].len(), 2, "parallel level");
        assert!(schedule_levels(&[vec![1], vec![0]]).is_err()); }
    #[test] fn memory_lru_eviction() {
        let mut mm = MemoryManager::new(100);
        mm.allocate("tex_a", 60, false).unwrap();
        mm.allocate("hero", 30, true).unwrap();
        mm.touch("tex_a");
        mm.allocate("tex_b", 50, false).unwrap(); // evicts LRU unpinned
        assert!(mm.used() <= 100); assert!(mm.allocs.contains_key("hero"), "pinned kept");
        assert!(mm.evictions >= 1);
        assert!(mm.allocate("huge", 200, false).is_err()); }
    #[test] fn serialization_roundtrip_and_corrupt() {
        let mut g = SceneGraph::new();
        let a = g.add("Apple King", Some(0), Transform::at(Vec3::new(1., 2., 3.)));
        g.nodes[a].tag = "hero".into();
        let text = serialize_scene(&g);
        let back = deserialize_scene(&text).unwrap();
        assert_eq!(back.nodes.len(), 2);
        assert_eq!(back.world_position(1), Vec3::new(1., 2., 3.));
        assert_eq!(back.nodes[1].tag, "hero");
        assert!(deserialize_scene(&text.replace("Apple", "Xpple")).is_err(), "corrupt caught");
        assert!(project_manifest("FruitWars").contains("\"characters\""));
        assert_eq!(KSTUDIO_FOLDERS.len(), 14); }
    #[test] fn dependency_dirty_propagation() {
        let mut dm = DependencyManager::default();
        dm.add("texture", &[]); dm.add("material", &["texture"]);
        dm.add("hero", &["material"]); dm.add("shot", &["hero"]);
        let order = dm.topo_order().unwrap();
        assert!(order.iter().position(|x| x == "texture")
            < order.iter().position(|x| x == "shot"));
        assert_eq!(dm.mark_changed("texture"), 3, "material+hero+shot dirty"); }
    #[test] fn node_and_shader_graph() {
        let mut g = NodeGraph::default();
        let a = g.add("const", vec![], 0.8);
        let b = g.add("const", vec![], 0.2);
        let t = g.add("const", vec![], 0.5);
        let mix = g.add("mix", vec![a, b, t], 0.);
        assert!((g.evaluate(mix).unwrap() - 0.5).abs() < 1e-6);
        assert!(g.to_wgsl(mix).unwrap().contains("mix("));
        let cyc = g.add("add", vec![mix], 0.);
        g.nodes[mix].inputs.push(cyc);
        assert!(g.evaluate(mix).is_err(), "cycle rejected"); }
    #[test] fn procedural_grid() {
        let m = grid_mesh(4, 4, 10., |x, z| (x * x + z * z).sqrt() * 0.1);
        assert_eq!(m.positions.len(), 25);
        assert_eq!(m.indices.len(), 4 * 4 * 2);
        assert!(m.normals.iter().all(|n| n.length() > 0.9)); }
}
