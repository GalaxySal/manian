use super::geo::quad_seg_dist;
use super::meshing::{MeshKey, build_mesh};
use super::mesh::Layer;
use super::roads::RoadClass;
use super::stream::{StreamConfig, StreamEvent, Streamer};
use super::{CHUNK, CHUNKS, MAP, World};
use crate::math::{vec2, vec3};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, OnceLock};

static HEAVY: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn heavy() -> std::sync::MutexGuard<'static, ()> {
    HEAVY.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn world() -> &'static World {
    static W: OnceLock<World> = OnceLock::new();
    W.get_or_init(|| World::generate(1))
}

#[test]
fn deterministic() {
    let _g = heavy();
    let a = world();
    let b = World::generate(1);
    assert_eq!(a.buildings.len(), b.buildings.len());
    assert_eq!(a.roads.edges.len(), b.roads.edges.len());
    for k in 0..200 {
        let x = (k as f32 * 7919.3) % MAP;
        let z = (k as f32 * 3571.7) % MAP;
        assert_eq!(a.height_at(x, z).to_bits(), b.height_at(x, z).to_bits());
    }
    for (x, y) in a.buildings.iter().zip(&b.buildings).step_by(97) {
        assert_eq!(x.corners, y.corners);
        assert_eq!(x.sign_text(), y.sign_text());
    }
    let c = World::generate(2);
    assert_ne!(a.buildings.len(), c.buildings.len());
}

#[test]
fn heights_continuous_across_chunks() {
    let _g = heavy();
    let w = world();
    for k in 1..CHUNKS {
        let edge = k as f32 * CHUNK;
        for i in 0..60 {
            let t = (i as f32 + 0.5) / 60.0 * MAP;
            for (x0, z0, x1, z1) in [(edge - 0.02, t, edge + 0.02, t), (t, edge - 0.02, t, edge + 0.02)] {
                let d = (w.height_at(x0, z0) - w.height_at(x1, z1)).abs();
                assert!(d < 0.25, "jump {d} at {x0},{z0}");
            }
        }
    }
}

#[test]
fn tile_borders_match() {
    let _g = heavy();
    let w = world();
    let c = w.plan.cities.first().map_or(vec2(MAP * 0.5, MAP * 0.5), |c| c.center);
    let (cx, cz) = ((c.x / CHUNK) as usize, (c.y / CHUNK) as usize);
    let a = build_mesh(w, MeshKey::tile(cx, cz, 1, 1, 0));
    let b = build_mesh(w, MeshKey::tile(cx, cz, 2, 1, 0));
    let border = a.key.origin().x + a.key.size();
    let collect = |m: &super::meshing::ChunkMesh| -> HashMap<i64, f32> {
        m.parts
            .iter()
            .filter(|p| p.layer == Layer::Terrain)
            .flat_map(|p| p.vertices.iter())
            .filter(|v| (v.pos[0] - border).abs() < 1e-3 && v.normal[1] > 140)
            .map(|v| ((v.pos[2] * 100.0) as i64, v.pos[1]))
            .collect()
    };
    let (ea, eb) = (collect(&a), collect(&b));
    let mut shared = 0;
    for (z, y) in &ea {
        if let Some(y2) = eb.get(z) {
            shared += 1;
            assert!((y - y2).abs() < 0.01);
        }
    }
    assert!(shared > 30);
}

#[test]
fn roads_connected() {
    let _g = heavy();
    let w = world();
    let n = w.roads.nodes.len();
    let mut comp = vec![usize::MAX; n];
    let mut sizes = Vec::new();
    for s in 0..n {
        if comp.get(s).copied() != Some(usize::MAX) {
            continue;
        }
        let id = sizes.len();
        let mut q = VecDeque::from([s]);
        let mut size = 0;
        if let Some(c) = comp.get_mut(s) {
            *c = id;
        }
        while let Some(u) = q.pop_front() {
            size += 1;
            for &e in w.roads.nodes.get(u).map_or(&[][..], |x| x.edges.as_slice()) {
                let Some(ed) = w.roads.edges.get(e as usize) else { continue };
                let v = if ed.a as usize == u { ed.b } else { ed.a } as usize;
                if comp.get(v).copied() == Some(usize::MAX) {
                    if let Some(c) = comp.get_mut(v) {
                        *c = id;
                    }
                    q.push_back(v);
                }
            }
        }
        sizes.push(size);
    }
    let (big, big_size) = sizes.iter().enumerate().max_by_key(|x| x.1).map_or((0, 0), |(i, s)| (i, *s));
    assert!(big_size as f32 > n as f32 * 0.9, "largest component {big_size} of {n}");
    for c in &w.plan.cities {
        let near = w.roads.nodes.iter().enumerate().filter(|(_, x)| x.pos.distance(c.center) < c.radius * 0.5).any(|(i, _)| comp.get(i) == Some(&big));
        assert!(near, "{} not connected", c.name);
    }
    assert!(w.roads.edges.iter().any(|e| e.class == RoadClass::Motorway));
    assert!(!w.roads.rails.is_empty());
}

#[test]
fn buildings_clear_of_roads_and_reachable() {
    let _g = heavy();
    let w = world();
    assert!(w.buildings.len() > 20_000);
    for b in &w.buildings {
        let c = b.center();
        let cx = (c.x / super::CELL) as usize;
        let cz = (c.y / super::CELL) as usize;
        for z in cz.saturating_sub(1)..=cz + 1 {
            for x in cx.saturating_sub(1)..=cx + 1 {
                for &(e, s) in w.roads.segs_in_cell(x, z) {
                    let (Some(ed), Some((p, q))) = (w.roads.edges.get(e as usize), w.roads.seg(e, s)) else { continue };
                    let d = quad_seg_dist(&b.corners, p.xz(), q.xz());
                    assert!(d >= ed.half_width() - 0.05, "building {} overlaps road {} by {}", b.id, e, ed.half_width() - d);
                }
            }
        }
        let door = b.entrances.first().map_or(c, |e| e.pos.xz());
        let hit = w.roads.nearest(door, 80.0, &|e| e.class.drivable());
        assert!(hit.is_some(), "building {} {:?} {:?} at {:?} has no road access", b.id, b.style, b.ground, c);
        assert!(w.roads.edges.get(b.road as usize).is_some());
    }
}

#[test]
fn places_named_and_queries_work() {
    let _g = heavy();
    let w = world();
    assert!(w.villages.len() >= 7);
    let mut names: Vec<&str> = w.villages.iter().map(|v| v.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), w.villages.len());
    for c in &w.plan.cities {
        assert!(w.place_name(c.center.x, c.center.y).contains(c.name));
        assert!(!w.is_water(c.center.x, c.center.y));
    }
    assert!(w.is_water(MAP * 0.5, MAP * 0.97));
    let n = w.normal_at(MAP * 0.5, MAP * 0.5);
    assert!(n.y > 0.0);
    let mut out = Vec::new();
    let c = w.plan.cities.first().map_or(vec2(0.0, 0.0), |c| c.center);
    w.buildings_in_aabb(&crate::math::Aabb::new(vec3(c.x - 300.0, -100.0, c.y - 300.0), vec3(c.x + 300.0, 1000.0, c.y + 300.0)), &mut out);
    assert!(!out.is_empty());
    let col = w.collision_chunk((c.x / CHUNK) as usize, (c.y / CHUNK) as usize);
    assert!(!col.prisms.is_empty() && !col.cylinders.is_empty());
    let mut conns = Vec::new();
    let node = w.roads.nodes.iter().position(|n| n.edges.len() >= 3).unwrap_or(0);
    w.roads.connections(node as u32, &mut conns);
    assert!(!conns.is_empty());
    assert!(w.pois.iter().any(|p| p.kind == super::buildings::PoiKind::Prison));
}

#[test]
fn mesh_budgets() {
    let _g = heavy();
    let w = world();
    let far = build_mesh(w, MeshKey::chunk(5, 5));
    assert!(far.triangles < 6000, "far chunk {}", far.triangles);
    let c = w.plan.cities.first().map_or(vec2(0.0, 0.0), |c| c.center);
    let key = MeshKey::tile((c.x / CHUNK) as usize, (c.y / CHUNK) as usize, 1, 1, 0);
    let near = build_mesh(w, key);
    assert!(near.triangles > 5000 && near.triangles < 150_000, "near tile {}", near.triangles);
    assert!(near.parts.iter().all(|p| p.bounds.is_valid()));
}

#[test]
fn streaming_delivers() {
    let _g = heavy();
    let w = Arc::new(World::generate(3));
    let c = w.plan.cities.first().map_or(vec2(0.0, 0.0), |c| c.center);
    let mut s = Streamer::new(w.clone(), StreamConfig { far: 2500.0, ..StreamConfig::default() });
    s.update(vec3(c.x, 0.0, c.y));
    let mut events = Vec::new();
    let mut ready = 0;
    let t = std::time::Instant::now();
    while s.pending() > 0 && t.elapsed().as_secs() < 240 {
        s.poll(&mut events);
        ready += events.iter().filter(|e| matches!(e, StreamEvent::Ready(_))).count();
        events.clear();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(ready > 16);
    let mut draw = Vec::new();
    s.drawable(&mut draw);
    assert!(!draw.is_empty());
    s.update(vec3(c.x + 3000.0, 0.0, c.y));
    s.poll(&mut events);
    assert!(events.iter().any(|e| matches!(e, StreamEvent::Evict(_))));
}

#[test]
fn generation_time() {
    let _g = heavy();
    let t = std::time::Instant::now();
    let w = World::generate(11);
    let ms = t.elapsed().as_secs_f32() * 1000.0;
    assert!(w.buildings.len() > 1000);
    if !cfg!(debug_assertions) {
        assert!(ms < 5000.0, "generate took {ms} ms");
    }
}
