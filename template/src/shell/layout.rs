use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Panel {
    pub visible: bool,
    pub width: u16,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Layout {
    pub left: Panel,
    pub right: Panel,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            left: Panel {
                visible: true,
                width: 224,
            },
            right: Panel {
                visible: true,
                width: 348,
            },
        }
    }
}

impl Layout {
    pub(super) fn panel_mut(&mut self, side: Side) -> &mut Panel {
        match side {
            Side::Left => &mut self.left,
            Side::Right => &mut self.right,
        }
    }

    pub(super) fn widths(self, available: f32) -> (f32, f32) {
        let left = if self.left.visible {
            self.left.width.clamp(160, 540) as f32
        } else {
            0.
        };
        let right = if self.right.visible {
            self.right.width.clamp(230, 640) as f32
        } else {
            0.
        };
        let budget = (available - 250.).max(0.);
        let scale = (budget / (left + right).max(1.)).min(1.);
        (left * scale, right * scale)
    }

    pub(super) fn resize(&mut self, side: Side, width: f32, available: f32) {
        let (left, right) = self.widths(available);
        let (min, max, opposite) = match side {
            Side::Left => (160_f32, 540_f32, right),
            Side::Right => (230_f32, 640_f32, left),
        };
        self.panel_mut(side).width = width
            .clamp(min, max.min(available - 250. - opposite).max(min))
            .round() as u16;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_windows_keep_room_for_content_without_forgetting_the_saved_width() {
        let mut layout = Layout::default();
        layout.resize(Side::Left, 290., 1200.);
        let (left, right) = layout.widths(720.);
        assert!(left + right <= 470.01);
        layout.left.visible = false;
        assert_eq!(layout.widths(720.), (0., 348.));
        layout.left.visible = true;
        assert_eq!(layout.widths(1200.), (290., 348.));
    }
}
