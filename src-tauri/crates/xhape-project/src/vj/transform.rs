use super::*;

/// A spatial transform, in units of the fitted picture (anchor) and composition (position).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Transform {
    #[serde(skip_serializing_if = "is_full")]
    pub scale: f32,
    #[serde(skip_serializing_if = "is_full")]
    pub scale_x: f32,
    #[serde(skip_serializing_if = "is_full")]
    pub scale_y: f32,
    #[serde(skip_serializing_if = "is_zero")]
    pub position: [f32; 2],
    #[serde(skip_serializing_if = "is_zero")]
    pub anchor: [f32; 2],
    #[serde(skip_serializing_if = "is_zero")]
    pub rotation: f32,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            scale: 1.0,
            scale_x: 1.0,
            scale_y: 1.0,
            position: [0.0; 2],
            anchor: [0.0; 2],
            rotation: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransformField {
    Scale,
    ScaleX,
    ScaleY,
    PositionX,
    PositionY,
    AnchorX,
    AnchorY,
    Rotation,
}

impl Transform {
    pub(super) fn set(&mut self, field: TransformField, value: f32) -> Result<()> {
        use TransformField::*;
        let (setting, (min, max)) = match field {
            Scale => (&mut self.scale, (0.0, MAX_SCALE)),
            ScaleX => (&mut self.scale_x, (0.0, MAX_SCALE)),
            ScaleY => (&mut self.scale_y, (0.0, MAX_SCALE)),
            PositionX => (&mut self.position[0], (-MAX_OFFSET, MAX_OFFSET)),
            PositionY => (&mut self.position[1], (-MAX_OFFSET, MAX_OFFSET)),
            AnchorX => (&mut self.anchor[0], (-MAX_OFFSET, MAX_OFFSET)),
            AnchorY => (&mut self.anchor[1], (-MAX_OFFSET, MAX_OFFSET)),
            Rotation => (&mut self.rotation, (-360.0, 360.0)),
        };
        *setting = super::apply::within(value, min, max)?;
        Ok(())
    }

    pub(super) fn valid(&self) -> bool {
        [self.scale, self.scale_x, self.scale_y]
            .iter()
            .all(|v| (0.0..=MAX_SCALE).contains(v))
            && self
                .position
                .iter()
                .chain(&self.anchor)
                .all(|v| (-MAX_OFFSET..=MAX_OFFSET).contains(v))
            && (-360.0..=360.0).contains(&self.rotation)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CropEdge {
    Left,
    Top,
    Right,
    Bottom,
}

impl CropEdge {
    pub(super) fn set(self, crop: &mut [f32; 4], value: f32) -> Result<()> {
        crop[self as usize] = super::apply::within(value, 0.0, 1.0)?;
        Ok(())
    }
}
