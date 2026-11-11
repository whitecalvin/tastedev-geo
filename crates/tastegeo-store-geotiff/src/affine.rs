//! Finite invertible two-dimensional TIFF grid transforms. Pixel coordinates are cell edges.
use super::{Envelope, StoreError};

#[derive(Clone, Copy, Debug)]
pub(super) struct Affine {
    pub coefficients: [f64; 6],
}

impl Affine {
    pub fn from_matrix(matrix: &[f64], anchor: f64) -> Result<Self, StoreError> {
        if matrix.len() != 16
            || matrix.iter().any(|v| !v.is_finite())
            || matrix[2] != 0.0
            || matrix[6] != 0.0
            || matrix[12..] != [0.0, 0.0, 0.0, 1.0]
        {
            return Err(StoreError::InvalidSchema);
        }
        let [a, b, c, d] = [matrix[0], matrix[1], matrix[4], matrix[5]];
        let determinant = a * d - b * c;
        if !determinant.is_finite() || determinant == 0.0 {
            return Err(StoreError::InvalidSchema);
        }
        Ok(Self {
            coefficients: [
                a,
                b,
                c,
                d,
                matrix[3] - anchor * (a + b),
                matrix[7] - anchor * (c + d),
            ],
        })
    }
    pub fn forward(self, world_x: f64, world_y: f64) -> [f64; 2] {
        let [a, b, c, d, tx, ty] = self.coefficients;
        [
            a * world_x + b * world_y + tx,
            c * world_x + d * world_y + ty,
        ]
    }
    pub fn inverse(self, world_x: f64, world_y: f64) -> [f64; 2] {
        let [a, b, c, d, tx, ty] = self.coefficients;
        let det = a * d - b * c;
        [
            (d * (world_x - tx) - b * (world_y - ty)) / det,
            (-c * (world_x - tx) + a * (world_y - ty)) / det,
        ]
    }
    pub fn envelope(self, width: u32, height: u32) -> Envelope {
        let points = [
            [0.0, 0.0],
            [f64::from(width), 0.0],
            [0.0, f64::from(height)],
            [f64::from(width), f64::from(height)],
        ]
        .map(|[x, y]| self.forward(x, y));
        Envelope::new(
            points.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
            points.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min),
            points
                .iter()
                .map(|p| p[0])
                .fold(f64::NEG_INFINITY, f64::max),
            points
                .iter()
                .map(|p| p[1])
                .fold(f64::NEG_INFINITY, f64::max),
        )
    }
}
