use super::{MAP_CELLS, Map, Zone};

pub fn zone_color(z: Zone) -> [u8; 3] {
    match z {
        Zone::Sea => [38, 72, 110],
        Zone::Beach => [222, 205, 160],
        Zone::Farmland => [150, 160, 90],
        Zone::Forest => [60, 100, 55],
        Zone::Mountain => [130, 120, 110],
        Zone::Village => [190, 150, 110],
        Zone::CityCenter => [200, 90, 80],
        Zone::CityResidential => [210, 170, 140],
        Zone::OldTown => [180, 120, 70],
        Zone::Industrial => [140, 140, 150],
        Zone::Port => [90, 100, 120],
        Zone::Park => [90, 150, 80],
        Zone::Prison => [60, 50, 60],
        Zone::River => [60, 110, 160],
    }
}

pub fn overview(map: &Map, size: u32) -> Vec<u8> {
    let n = size.max(1) as usize;
    let mut px = vec![0u8; n * n * 4];
    for (j, row) in px.chunks_exact_mut(n * 4).enumerate() {
        for (i, p) in row.chunks_exact_mut(4).enumerate() {
            let ci = i * MAP_CELLS / n;
            let cj = j * MAP_CELLS / n;
            let z = map.zones.get(cj * MAP_CELLS + ci).copied().unwrap_or_default();
            let c = zone_color(z);
            p.copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    px
}
