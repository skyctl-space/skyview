//! Gesture state machine: pointer events in (with the host's clock), view changes and tap / long-press events out.
//! Pure, so a pinch is a unit test (no browser, no touch simulation) and time is an argument, never read from a clock.
use crate::View;

#[derive(Clone, Debug, PartialEq)]
pub enum GEvent {
    ViewChanged,
    Tap { x: f64, y: f64 },
    LongPress { x: f64, y: f64 },
}

struct Down {
    x: f64,
    y: f64,
    t: f64,
    moved: f64,
    long_fired: bool,
}

pub struct Gestures {
    ptrs: Vec<(i32, f64, f64)>,
    anchor: Option<(f64, f64)>,
    down: Option<Down>,
    pinch: Option<(f64, (f64, f64))>,
    pub tap_slop_px: f64,
    pub long_press_ms: f64,
}

impl Default for Gestures {
    fn default() -> Self {
        Gestures {
            ptrs: vec![],
            anchor: None,
            down: None,
            pinch: None,
            tap_slop_px: 8.0,
            long_press_ms: 500.0,
        }
    }
}

impl Gestures {
    pub fn pointer_down(&mut self, v: &View, id: i32, x: f64, y: f64, t: f64) {
        self.ptrs.retain(|p| p.0 != id);
        self.ptrs.push((id, x, y));
        match self.ptrs.len() {
            1 => {
                self.anchor = Some(v.unproject(x, y));
                self.down = Some(Down {
                    x,
                    y,
                    t,
                    moved: 0.0,
                    long_fired: false,
                });
            }
            2 => {
                let (a, b) = (self.ptrs[0], self.ptrs[1]);
                self.pinch = Some((
                    (a.1 - b.1).hypot(a.2 - b.2),
                    ((a.1 + b.1) / 2.0, (a.2 + b.2) / 2.0),
                ));
                self.down = None;
            }
            _ => {}
        }
    }
    pub fn pointer_move(&mut self, v: &mut View, id: i32, x: f64, y: f64) -> Vec<GEvent> {
        let Some(p) = self.ptrs.iter_mut().find(|p| p.0 == id) else {
            return vec![];
        };
        p.1 = x;
        p.2 = y;
        if self.ptrs.len() == 1 {
            if let Some(d) = self.down.as_mut() {
                d.moved = d.moved.max((x - d.x).hypot(y - d.y));
            }
            if let Some(a) = self.anchor {
                v.drag_to(a, x, y);
                return vec![GEvent::ViewChanged];
            }
        } else if self.ptrs.len() == 2 {
            let (a, b) = (self.ptrs[0], self.ptrs[1]);
            let d = (a.1 - b.1).hypot(a.2 - b.2);
            let m = ((a.1 + b.1) / 2.0, (a.2 + b.2) / 2.0);
            if let Some((pd, pm)) = self.pinch {
                if d > 4.0 && pd > 4.0 {
                    v.zoom_at(d / pd, pm.0, pm.1);
                }
                let anchor = v.unproject(pm.0, pm.1);
                v.drag_to(anchor, m.0, m.1);
            }
            self.pinch = Some((d, m));
            return vec![GEvent::ViewChanged];
        }
        vec![]
    }
    pub fn pointer_up(&mut self, v: &View, id: i32, t: f64) -> Vec<GEvent> {
        let was_one = self.ptrs.len() == 1;
        self.ptrs.retain(|p| p.0 != id);
        let mut out = vec![];
        if was_one {
            if let Some(d) = self.down.take() {
                if d.moved < self.tap_slop_px && !d.long_fired && t - d.t < self.long_press_ms {
                    out.push(GEvent::Tap { x: d.x, y: d.y });
                }
            }
        }
        if self.ptrs.len() == 1 {
            let p = self.ptrs[0];
            self.anchor = Some(v.unproject(p.1, p.2));
        }
        if self.ptrs.len() < 2 {
            self.pinch = None;
        }
        if self.ptrs.is_empty() {
            self.anchor = None;
            self.down = None;
        }
        out
    }
    /// Call from a timer or the frame loop with the host's clock.
    pub fn tick(&mut self, t: f64) -> Vec<GEvent> {
        if let Some(d) = self.down.as_mut() {
            if !d.long_fired && d.moved < self.tap_slop_px && t - d.t >= self.long_press_ms {
                d.long_fired = true;
                return vec![GEvent::LongPress { x: d.x, y: d.y }];
            }
        }
        vec![]
    }
    pub fn wheel(&mut self, v: &mut View, delta_y: f64, x: f64, y: f64) -> Vec<GEvent> {
        v.zoom_at((-delta_y * 0.0015).exp(), x, y);
        vec![GEvent::ViewChanged]
    }
    pub fn cancel(&mut self) {
        self.ptrs.clear();
        self.down = None;
        self.pinch = None;
        self.anchor = None;
    }
}
