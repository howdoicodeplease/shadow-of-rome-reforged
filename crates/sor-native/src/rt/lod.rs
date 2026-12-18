//! Ray tracing a high-poly model at the detail the view needs.
//!
//! [`ClusterLod`] owns a model's cluster hierarchy ([`crate::cluster`]) and
//! each frame hands the ray tracing scene the cut for the current eye. On
//! any GPU that is an ordinary acceleration structure over fewer triangles.
//! The clusters are also exactly what NVIDIA's cluster acceleration
//! structures (RTX Mega Geometry) take, so a backend with access to
//! `VK_NV_cluster_acceleration_structure` can build one small structure per
//! cluster once and only re-link them when the cut changes.

use super::{RtMesh, RtScene, RtVertex};
use crate::cluster::{ClusterLimits, ClusterMesh};

pub struct ClusterLod {
    mesh: ClusterMesh,
    vertices: Vec<RtVertex>,
    indices: Vec<u32>,
    cut: Vec<u32>,
    opaque: bool,
    rebuilt: bool,
}

impl ClusterLod {
    /// Builds the hierarchy; do it once when the model loads (about a second
    /// per million triangles).
    pub fn new(vertices: Vec<RtVertex>, indices: &[u32], opaque: bool, limits: ClusterLimits) -> Self {
        let positions: Vec<[f32; 3]> = vertices.iter().map(|v| v.pos).collect();
        let mesh = ClusterMesh::build(&positions, indices, limits);
        Self { mesh, vertices, indices: Vec::new(), cut: Vec::new(), opaque, rebuilt: false }
    }

    /// The tolerance for an error of `pixels` on a screen `height` pixels
    /// high with a vertical field of view of `fov_y` radians.
    pub fn tolerance(pixels: f32, fov_y: f32, height: f32) -> f32 {
        pixels * 2.0 * (fov_y * 0.5).tan() / height.max(1.0)
    }

    /// Submits this frame's detail under `key` and returns its triangle
    /// count. `eye` is in the model's own space. Call every frame the model
    /// is drawn, then add its instance as for any dynamic mesh.
    pub fn submit(&mut self, scene: &mut RtScene, key: u64, eye: [f32; 3], tolerance: f32) -> usize {
        let cut = self.mesh.select(eye, tolerance);
        self.rebuilt = cut != self.cut || self.indices.is_empty();
        if self.rebuilt {
            self.indices = self.mesh.indices(&cut);
            self.cut = cut;
        }
        scene.set_dynamic(key, &RtMesh { vertices: &self.vertices, indices: &self.indices, opaque: self.opaque, micromap: None });
        self.indices.len() / 3
    }

    /// Whether the last [`submit`](Self::submit) changed the cut.
    pub fn changed(&self) -> bool {
        self.rebuilt
    }

    pub fn clusters(&self) -> &ClusterMesh {
        &self.mesh
    }

    /// The clusters of the current cut.
    pub fn cut(&self) -> &[u32] {
        &self.cut
    }
}
