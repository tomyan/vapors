//! Perspective and orthographic projections, and projecting a point.

use crate::View;
use crate::error::{SceneError, finite_scalar};
use glam::camera::rh::proj::directx;
use glam::{Mat4, Vec3, Vec4Swizzles};
use std::f32::consts::PI;

/// A validated camera projection. Depth runs 0 at `near` to 1 at `far`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projection {
    kind: Kind,
    near: f32,
    far: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Perspective { vertical_fov: f32 },
    Orthographic { height: f32 },
    OrthographicShorter { extent: f32 },
}

impl Projection {
    /// Whether rays through the viewport meet at the eye (perspective),
    /// rather than running parallel (either orthographic kind): what a
    /// specular highlight needs to find its view direction.
    #[must_use]
    pub fn is_perspective(&self) -> bool {
        matches!(self.kind, Kind::Perspective { .. })
    }

    /// A perspective projection. Refuses a non-finite value, a field of
    /// view outside (0, pi), `near <= 0` and `far <= near`.
    ///
    /// # Errors
    ///
    /// [`SceneError::NonFinite`], [`SceneError::FieldOfView`],
    /// [`SceneError::NearNotPositive`], [`SceneError::FarNotBeyondNear`]
    /// or [`SceneError::MatrixNotFinite`] (a field of view so small its
    /// matrix overflows).
    pub fn perspective(vertical_fov: f32, near: f32, far: f32) -> Result<Self, SceneError> {
        finite_scalar("Projection::perspective vertical_fov", vertical_fov)?;
        if vertical_fov <= 0.0 || vertical_fov >= PI {
            return Err(SceneError::FieldOfView {
                radians: vertical_fov,
            });
        }
        finite_scalar("Projection::perspective near", near)?;
        if near <= 0.0 {
            return Err(SceneError::NearNotPositive { near });
        }
        Self::with_depth(Kind::Perspective { vertical_fov }, near, far)
    }

    /// An orthographic projection `height` world units tall; its width
    /// follows the viewport's aspect. `near` may be zero or negative.
    ///
    /// # Errors
    ///
    /// [`SceneError::NonFinite`], [`SceneError::HeightNotPositive`],
    /// [`SceneError::FarNotBeyondNear`] or [`SceneError::MatrixNotFinite`]
    /// (a height so small its matrix overflows).
    pub fn orthographic(height: f32, near: f32, far: f32) -> Result<Self, SceneError> {
        finite_scalar("Projection::orthographic height", height)?;
        if height <= 0.0 {
            return Err(SceneError::HeightNotPositive { height });
        }
        finite_scalar("Projection::orthographic near", near)?;
        Self::with_depth(Kind::Orthographic { height }, near, far)
    }

    /// An orthographic projection `extent` world units across the
    /// viewport's shorter side, its height on a landscape viewport and
    /// its width on a portrait one; the longer side follows the aspect.
    /// `near` may be zero or negative.
    ///
    /// # Errors
    ///
    /// As [`Projection::orthographic`], `extent` refused as the height is.
    pub fn orthographic_shorter(extent: f32, near: f32, far: f32) -> Result<Self, SceneError> {
        finite_scalar("Projection::orthographic_shorter extent", extent)?;
        if extent <= 0.0 {
            return Err(SceneError::HeightNotPositive { height: extent });
        }
        finite_scalar("Projection::orthographic_shorter near", near)?;
        Self::with_depth(Kind::OrthographicShorter { extent }, near, far)
    }

    fn with_depth(kind: Kind, near: f32, far: f32) -> Result<Self, SceneError> {
        finite_scalar("Projection far", far)?;
        if far <= near {
            return Err(SceneError::FarNotBeyondNear { near, far });
        }
        let projection = Self { kind, near, far };
        projection.build(1.0)?;
        Ok(projection)
    }

    /// View space to clip space for a viewport of `aspect` (width /
    /// height).
    ///
    /// # Errors
    ///
    /// [`SceneError::AspectNotPositive`], [`SceneError::NonFinite`] or
    /// [`SceneError::MatrixNotFinite`] (an aspect so extreme the matrix
    /// overflows).
    // Inline: scene3d calls it from another crate since the split, and
    // the release profile has no LTO.
    #[inline]
    pub fn matrix(&self, aspect: f32) -> Result<Mat4, SceneError> {
        finite_scalar("the viewport aspect ratio", aspect)?;
        if aspect <= 0.0 {
            return Err(SceneError::AspectNotPositive { aspect });
        }
        self.build(aspect)
    }

    /// The matrix for `aspect`, refused when any element is not finite.
    fn build(&self, aspect: f32) -> Result<Mat4, SceneError> {
        let matrix = self.raw_matrix(aspect);
        if matrix.is_finite() {
            return Ok(matrix);
        }
        Err(SceneError::MatrixNotFinite {
            what: "Projection::matrix",
            inputs: format!("{self:?}, aspect {aspect}"),
        })
    }

    fn raw_matrix(&self, aspect: f32) -> Mat4 {
        match self.kind {
            Kind::Perspective { vertical_fov } => {
                directx::perspective(vertical_fov, aspect, self.near, self.far)
            }
            Kind::Orthographic { height } => self.orthographic_matrix(height, aspect),
            Kind::OrthographicShorter { extent } if aspect < 1.0 => {
                self.orthographic_matrix(extent / aspect, aspect)
            }
            Kind::OrthographicShorter { extent } => self.orthographic_matrix(extent, aspect),
        }
    }

    fn orthographic_matrix(&self, height: f32, aspect: f32) -> Mat4 {
        let (half_h, half_w) = (height / 2.0, height / 2.0 * aspect);
        directx::orthographic(-half_w, half_w, -half_h, half_h, self.near, self.far)
    }
}

/// World space to clip space: `projection * view`. Every scene draw
/// takes its camera from this one matrix, ground and objects alike.
///
/// # Errors
///
/// As [`Projection::matrix`].
pub fn view_projection(
    projection: &Projection,
    view: &View,
    aspect: f32,
) -> Result<Mat4, SceneError> {
    Ok(projection.matrix(aspect)? * view.matrix())
}

/// A world point through `view_projection` to normalised device
/// coordinates: x and y from -1 to 1 (+Y up), z the depth from 0 to 1.
/// `None` happens only under a perspective projection, for a point at
/// or behind the eye plane (`w <= 0`), which has no position on screen.
/// Under an orthographic projection `w` is always 1, so every point
/// projects, one behind the eye included; a point outside `near..far`
/// has z outside 0..1. Under either, a point beyond the frustum's sides
/// is returned as is, with x or y outside -1..1.
#[must_use]
pub fn project(view_projection: Mat4, point: Vec3) -> Option<Vec3> {
    let clip = view_projection * point.extend(1.0);
    (clip.w > 0.0).then(|| clip.xyz() / clip.w)
}

#[cfg(test)]
#[path = "projection_tests.rs"]
mod tests;
