use model::*;

/// Piece coordinates relative to the lower left of the front face. Positive Z
/// projects into the room. Round pieces are cylinders along local Z.
#[derive(Clone, Debug)]
pub struct PullPart {
    pub centre: [Um; 3],
    pub size: [Um; 3],
    pub round: bool,
}
#[derive(Clone, Debug)]
pub struct Pull {
    pub handle: Handle,
    pub centre: [Um; 2],
    pub holes: Vec<[Um; 2]>,
    pub pieces: Vec<PullPart>,
}
impl Pull {
    pub fn new(handle: Handle, w: Um, h: Um, hand: Hand) -> Result<Self, String> {
        let Handle {
            style,
            horizontal,
            pitch,
            ..
        } = handle;
        if style.two_bolts() && (!(mm(32)..=mm(640)).contains(&pitch) || pitch.0 % 2 != 0) {
            return Err("Use a handle spacing of 32–640 mm in 0.002 mm increments".into());
        }
        let bar = style.two_bolts() || style == PullStyle::TBar;
        let x = if horizontal && bar {
            Um(w.0 / 2)
        } else if hand == Hand::Left {
            w - mm(30)
        } else {
            mm(30)
        };
        let y = Um(h.0 / 2);
        let centre = [x, y];
        let orient = |offset: Um| {
            if horizontal {
                [x + offset, y]
            } else {
                [x, y + offset]
            }
        };
        let holes = if style.two_bolts() {
            vec![orient(Um(-pitch.0 / 2)), orient(Um(pitch.0 / 2))]
        } else {
            vec![centre]
        };
        let mut pieces = vec![];
        let mut add = |xy: [Um; 2], width: Um, length: Um, start: i64, end: i64, round: bool| {
            let [sx, sy] = if horizontal {
                [length, width]
            } else {
                [width, length]
            };
            pieces.push(PullPart {
                centre: [xy[0], xy[1], Um((start + end) * 500)],
                size: [sx, sy, mm(end - start)],
                round,
            });
        };
        match style {
            PullStyle::Square => add(centre, mm(16), mm(16), 0, 10, false),
            PullStyle::Round => {
                add(centre, mm(20), mm(20), 0, 3, true);
                add(centre, mm(11), mm(11), 3, 18, true);
                add(centre, mm(30), mm(30), 18, 26, true);
                add(centre, mm(24), mm(24), 26, 28, true);
            }
            PullStyle::TBar => {
                add(centre, mm(12), mm(12), 0, 22, true);
                add(centre, mm(12), mm(60), 22, 34, false);
            }
            PullStyle::Bridge | PullStyle::Deco => {
                for &hole in &holes {
                    add(hole, mm(12), mm(12), 0, 22, false);
                }
                if style == PullStyle::Bridge {
                    add(centre, mm(12), pitch + mm(12), 22, 32, false);
                } else {
                    add(centre, mm(22), pitch + mm(32), 22, 27, false);
                    add(centre, mm(16), pitch + mm(18), 27, 31, false);
                    add(centre, mm(9), pitch + mm(6), 31, 34, false);
                }
            }
        }
        for part in &pieces {
            for (axis, span) in [w, h].into_iter().enumerate() {
                let half = Um(part.size[axis].0 / 2);
                let edge = if axis == 0 && bar && horizontal {
                    mm(22)
                } else {
                    mm(5)
                };
                if part.centre[axis] - half < edge || part.centre[axis] + half > span - edge {
                    return Err("Handle exceeds the clear face. Reduce spacing, rotate the handle or choose a knob.".into());
                }
            }
        }
        Ok(Self {
            handle,
            centre,
            holes,
            pieces,
        })
    }
    /// Keep each handle inside its half of the gap between shared pivots.
    /// Conservative lower cosine bounds and full projection avoid rounding up clearance.
    pub fn shared_limit(&self, pivot: Um, support_width: Um) -> u8 {
        // Half of the support and reveal, leaving one millimetre per leaf.
        let margin = (support_width.0 + REVEAL.0) / 2 - 1000;
        for (angle, cos) in [
            (90, 0),
            (85, 87),
            (80, 173),
            (75, 258),
            (70, 342),
            (60, 500),
            (45, 707),
            (30, 866),
        ] {
            if self.pieces.iter().all(|p| {
                let near = (pivot - p.centre[0]).0.abs() - p.size[0].0 / 2;
                let projection = p.centre[2].0 + p.size[2].0 / 2 - 2000;
                near * cos / 1000 + margin
                    >= if angle == 30 {
                        (projection + 1) / 2
                    } else {
                        projection
                    }
            }) {
                return angle;
            }
        }
        0
    }
}
