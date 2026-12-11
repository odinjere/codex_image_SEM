use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Particle {
    pub id: u32,
    pub centroid_x: f64,
    pub centroid_y: f64,
    pub area_pixels: f64,
    pub perimeter_pixels: f64,
    pub circularity: f64,
    pub aspect_ratio: f64,
    pub bounding_x: u32,
    pub bounding_y: u32,
    pub bounding_w: u32,
    pub bounding_h: u32,
    pub mean_intensity: f64,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ParticleDetectionParams {
    pub threshold: u8,
    pub min_area: f64,
    pub max_area: f64,
    pub min_circularity: f64,
    pub dark_particles: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ParticleResults {
    pub count: u32,
    pub particles: Vec<Particle>,
    pub total_area: f64,
    pub mean_area: f64,
    pub mean_circularity: f64,
    pub mask: Vec<u8>,
}

/// Union-find data structure for merging labels across parallel chunks.
struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, x: usize) -> usize {
        if self.parent[x] != x {
            self.parent[x] = self.find(self.parent[x]);
        }
        self.parent[x]
    }

    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            // Union by rank: keep the smaller root as the canonical label
            self.parent[ra] = rb;
        }
    }
}

/// Run BFS flood fill within a horizontal chunk of the image.
/// Returns (labels, components) for the chunk. Labels are local to the chunk
/// (starting from 1), and pixel indices are in the global coordinate space.
fn bfs_chunk(
    binary: &[bool],
    w: usize,
    _h: usize,
    y_start: usize,
    y_end: usize,
) -> (Vec<i32>, Vec<Vec<usize>>) {
    let chunk_h = y_end - y_start;
    let mut local_labels = vec![0i32; w * chunk_h];
    let mut components: Vec<Vec<usize>> = Vec::new();
    let mut current_label = 1i32;

    for local_y in 0..chunk_h {
        let global_y = y_start + local_y;
        for x in 0..w {
            let gidx = global_y * w + x;
            let lidx = local_y * w + x;
            if !binary[gidx] || local_labels[lidx] != 0 {
                continue;
            }
            let mut queue = VecDeque::new();
            let mut component = Vec::new();
            queue.push_back((x, local_y));
            local_labels[lidx] = current_label;

            while let Some((cx, cy)) = queue.pop_front() {
                let gidx = cy * w + cx;
                component.push(gidx);
                let neighbors = [
                    (cx as isize - 1, cy as isize),
                    (cx as isize + 1, cy as isize),
                    (cx as isize, cy as isize - 1),
                    (cx as isize, cy as isize + 1),
                ];
                for (nx, ny) in neighbors {
                    if nx < 0 || ny < 0 || nx >= w as isize || ny >= chunk_h as isize {
                        continue;
                    }
                    let nx = nx as usize;
                    let ny = ny as usize;
                    let gidx = (y_start + ny) * w + nx;
                    let lidx = ny * w + nx;
                    if binary[gidx] && local_labels[lidx] == 0 {
                        local_labels[lidx] = current_label;
                        queue.push_back((nx, ny));
                    }
                }
            }
            components.push(component);
            current_label += 1;
        }
    }
    (local_labels, components)
}

/// Merge labels across chunk boundaries. For each pair of vertically adjacent
/// pixels across the boundary, if both are foreground, union their labels.
#[allow(clippy::too_many_arguments)]
fn merge_boundary_labels(
    binary: &[bool],
    w: usize,
    y_boundary: usize,
    local_labels_above: &[i32],
    local_labels_below: &[i32],
    uf: &mut UnionFind,
    offset_above: usize,
    offset_below: usize,
) {
    for x in 0..w {
        let idx_above = y_boundary * w + x;
        let idx_below = (y_boundary + 1) * w + x;
        if binary[idx_above] && binary[idx_below] {
            let la = local_labels_above[idx_above - offset_above];
            let lb = local_labels_below[idx_below - offset_below];
            if la > 0 && lb > 0 {
                uf.union(la as usize, lb as usize);
            }
        }
    }
}

#[tauri::command]
pub fn detect_particles(
    image_data: Vec<u8>,
    width: u32,
    height: u32,
    params: ParticleDetectionParams,
) -> Result<ParticleResults, String> {
    let w = width as usize;
    let h = height as usize;
    let size = w * h;
    if image_data.len() != size {
        return Err("image_data length does not match width*height".to_string());
    }

    let binary: Vec<bool> = image_data
        .par_iter()
        .map(|&p| {
            if params.dark_particles {
                p < params.threshold
            } else {
                p >= params.threshold
            }
        })
        .collect();

    // Split into horizontal chunks (one per rayon thread, minimum 64 rows each)
    let num_threads = rayon::current_num_threads();
    let chunk_rows = (h / num_threads).max(64).min(h);
    let chunk_count = h.div_ceil(chunk_rows);

    // Run BFS on each chunk in parallel
    let chunk_results: Vec<(Vec<i32>, Vec<Vec<usize>>)> = (0..chunk_count)
        .into_par_iter()
        .map(|i| {
            let y_start = i * chunk_rows;
            let y_end = ((i + 1) * chunk_rows).min(h);
            bfs_chunk(&binary, w, h, y_start, y_end)
        })
        .collect();

    // Flatten local labels into a single global label vector with offsets
    // Also track which chunk each local label came from for boundary merging
    let mut global_labels = vec![0i32; size];
    let mut local_offsets: Vec<usize> = Vec::with_capacity(chunk_count); // starting local label offset per chunk
    let mut next_local_label = 1i32;

    for (i, (local_labels, _components)) in chunk_results.iter().enumerate() {
        let y_start = i * chunk_rows;
        local_offsets.push(next_local_label as usize);
        let local_max = local_labels.iter().copied().max().unwrap_or(0);
        let chunk_len = w * chunk_rows.min(h - y_start);
        for (idx, &l) in local_labels.iter().enumerate().take(chunk_len) {
            let gidx = y_start * w + idx;
            if l > 0 {
                global_labels[gidx] = l + next_local_label - 1;
            }
        }
        next_local_label += local_max;
    }

    // Merge across chunk boundaries using union-find
    let total_labels = (next_local_label - 1) as usize;
    let mut uf = UnionFind::new(total_labels + 1); // index 0 unused

    for i in 0..chunk_count - 1 {
        let y_boundary_start = i * chunk_rows;
        let y_boundary = y_boundary_start + chunk_rows - 1;
        if y_boundary + 1 >= h {
            break;
        }
        let (local_above, _) = &chunk_results[i];
        let (local_below, _) = &chunk_results[i + 1];
        let offset_above = y_boundary_start * w;
        let offset_below = (i + 1) * chunk_rows * w;
        merge_boundary_labels(
            &binary,
            w,
            y_boundary,
            local_above,
            local_below,
            &mut uf,
            offset_above,
            offset_below,
        );
    }

    // Remap labels: each pixel gets its root label
    // Collect pixel lists per root label
    let mut root_to_pixels: std::collections::HashMap<usize, Vec<usize>> =
        std::collections::HashMap::new();
    for (idx, &label) in global_labels.iter().enumerate().take(size) {
        let l = label as usize;
        if l > 0 {
            let root = uf.find(l);
            root_to_pixels.entry(root).or_default().push(idx);
        }
    }

    // Build components sorted by pixel count (largest first for deterministic output)
    let mut components: Vec<(usize, Vec<usize>)> = root_to_pixels.into_iter().collect();
    components.sort_by(|a, b| b.1.len().cmp(&a.1.len()));

    let mut particles = Vec::new();
    let mut mask = vec![0u8; size];
    let mut total_area = 0.0;
    let mut total_circularity = 0.0;

    for (label_idx, (_root, comp)) in components.iter().enumerate() {
        let area = comp.len() as f64;
        if area < params.min_area || area > params.max_area {
            continue;
        }

        let mut min_x = usize::MAX;
        let mut min_y = usize::MAX;
        let mut max_x = 0usize;
        let mut max_y = 0usize;
        let mut sx = 0.0;
        let mut sy = 0.0;
        let mut intensity = 0.0;
        let mut perimeter = 0.0;

        for &idx in comp {
            let x = idx % w;
            let y = idx / w;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
            sx += x as f64;
            sy += y as f64;
            intensity += image_data[idx] as f64;

            let neighbors = [
                (x as isize - 1, y as isize),
                (x as isize + 1, y as isize),
                (x as isize, y as isize - 1),
                (x as isize, y as isize + 1),
            ];
            if neighbors.iter().any(|(nx, ny)| {
                *nx < 0
                    || *ny < 0
                    || *nx >= w as isize
                    || *ny >= h as isize
                    || !binary[*ny as usize * w + *nx as usize]
            }) {
                perimeter += 1.0;
            }
        }

        let circularity = if perimeter > 0.0 {
            (4.0 * std::f64::consts::PI * area) / (perimeter * perimeter)
        } else {
            0.0
        };
        if circularity < params.min_circularity {
            continue;
        }

        for &idx in comp {
            mask[idx] = (label_idx % 255 + 1) as u8;
        }

        let bw = (max_x - min_x + 1) as u32;
        let bh = (max_y - min_y + 1) as u32;
        let aspect_ratio = if bh > 0 { bw as f64 / bh as f64 } else { 0.0 };

        let particle = Particle {
            id: (particles.len() + 1) as u32,
            centroid_x: sx / area,
            centroid_y: sy / area,
            area_pixels: area,
            perimeter_pixels: perimeter,
            circularity,
            aspect_ratio,
            bounding_x: min_x as u32,
            bounding_y: min_y as u32,
            bounding_w: bw,
            bounding_h: bh,
            mean_intensity: intensity / area,
        };

        total_area += area;
        total_circularity += circularity;
        particles.push(particle);
    }

    let count = particles.len() as u32;
    Ok(ParticleResults {
        count,
        particles,
        total_area,
        mean_area: if count > 0 {
            total_area / count as f64
        } else {
            0.0
        },
        mean_circularity: if count > 0 {
            total_circularity / count as f64
        } else {
            0.0
        },
        mask,
    })
}

/// Fast particle count: binary threshold + connected component labeling only.
/// Skips centroid, perimeter, circularity, and bounding box computation.
#[tauri::command]
pub fn count_particles(
    image_data: Vec<u8>,
    width: u32,
    height: u32,
    params: ParticleDetectionParams,
) -> Result<u32, String> {
    let w = width as usize;
    let h = height as usize;
    let size = w * h;
    if image_data.len() != size {
        return Err("image_data length does not match width*height".to_string());
    }

    // Fast path: threshold + count connected components (area filter only)
    let binary: Vec<bool> = image_data
        .par_iter()
        .map(|&p| {
            if params.dark_particles {
                p < params.threshold
            } else {
                p >= params.threshold
            }
        })
        .collect();

    let mut labels = vec![0i32; size];
    let mut count = 0u32;

    for idx in 0..size {
        if !binary[idx] || labels[idx] != 0 {
            continue;
        }
        // BFS to find component
        let mut queue = VecDeque::new();
        let mut area = 0.0f64;
        queue.push_back(idx);
        labels[idx] = 1;

        while let Some(cur) = queue.pop_front() {
            area += 1.0;
            let x = cur % w;
            let y = cur / w;
            let neighbors = [
                (x as isize - 1, y as isize),
                (x as isize + 1, y as isize),
                (x as isize, y as isize - 1),
                (x as isize, y as isize + 1),
            ];
            for (nx, ny) in neighbors {
                if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize {
                    continue;
                }
                let nidx = ny as usize * w + nx as usize;
                if binary[nidx] && labels[nidx] == 0 {
                    labels[nidx] = 1;
                    queue.push_back(nidx);
                }
            }
        }

        if area >= params.min_area && area <= params.max_area {
            count += 1;
        }
    }

    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Create a synthetic 10x10 image with two known blobs (foreground = 255).
    /// Blob 1: 3x3 block at (1,1)
    /// Blob 2: 2x2 block at (7,7)
    fn make_test_image() -> (Vec<u8>, u32, u32) {
        let w = 10u32;
        let h = 10u32;
        let mut data = vec![0u8; (w * h) as usize];

        // Blob 1: 3x3 at top-left
        for y in 1..4 {
            for x in 1..4 {
                data[(y * w + x) as usize] = 255;
            }
        }
        // Blob 2: 2x2 at bottom-right
        for y in 7..9 {
            for x in 7..9 {
                data[(y * w + x) as usize] = 255;
            }
        }

        (data, w, h)
    }

    fn default_params() -> ParticleDetectionParams {
        ParticleDetectionParams {
            threshold: 128,
            min_area: 2.0,
            max_area: 1000.0,
            min_circularity: 0.0,
            dark_particles: false,
        }
    }

    #[test]
    fn test_detect_particles_finds_two_blobs() {
        let (data, w, h) = make_test_image();
        let params = default_params();
        let result = detect_particles(data, w, h, params).unwrap();
        assert_eq!(result.count, 2, "should detect exactly 2 particles");
        assert_eq!(result.particles.len(), 2);
    }

    #[test]
    fn test_count_particles_matches_detect_count() {
        let (data, w, h) = make_test_image();
        let params = default_params();
        let detect_result = detect_particles(data.clone(), w, h, params.clone()).unwrap();
        let count_result = count_particles(data, w, h, params).unwrap();
        assert_eq!(
            detect_result.count, count_result,
            "count_particles must return the same count as detect_particles"
        );
    }

    #[test]
    fn test_count_particles_empty_image() {
        let data = vec![0u8; 100]; // 10x10, all black
        let params = default_params();
        let count = count_particles(data, 10, 10, params).unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn test_detect_particles_area_filter_consistency() {
        let (data, w, h) = make_test_image();
        let params = ParticleDetectionParams {
            min_area: 5.0, // only blob 1 (3x3=9px) passes; blob 2 (2x2=4px) filtered out
            ..default_params()
        };
        let detect_result = detect_particles(data.clone(), w, h, params.clone()).unwrap();
        let count_result = count_particles(data, w, h, params).unwrap();
        assert_eq!(detect_result.count, 1);
        assert_eq!(count_result, 1);
    }

    #[test]
    fn test_detect_particles_wrong_size_returns_error() {
        let data = vec![0u8; 50]; // wrong size for 10x10
        let params = default_params();
        let result = detect_particles(data, 10, 10, params);
        assert!(result.is_err());
    }
}
