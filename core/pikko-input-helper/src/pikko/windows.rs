//! The compositor's window list as `pikko-labwc` reports it.

use pikko_agent::computer::Rect;

pub const STATE_FOCUSED: u32 = 1;
pub const STATE_MINIMISED: u32 = 2;
pub const STATE_MAXIMISED: u32 = 4;
pub const STATE_FULLSCREEN: u32 = 8;

/// One compositor window, fields as `pikko-labwc` sends them. `rect` is the
/// client area in layout points (R20).
#[derive(Debug, Clone, PartialEq)]
pub struct CompWindow {
    pub id: u32,
    pub pid: i32,
    pub app_id: String,
    pub title: String,
    pub rect: Rect,
    pub output: String,
    pub stacking: u32,
    pub state: u32,
}

impl CompWindow {
    pub fn focused(&self) -> bool { self.state & STATE_FOCUSED != 0 }
    pub fn minimised(&self) -> bool { self.state & STATE_MINIMISED != 0 }
    pub fn maximised(&self) -> bool { self.state & STATE_MAXIMISED != 0 }
    pub fn fullscreen(&self) -> bool { self.state & STATE_FULLSCREEN != 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pikko_agent::computer::Rect;

    fn w(state: u32) -> CompWindow {
        CompWindow {
            id: 1, pid: 2, app_id: "a".into(), title: "t".into(),
            rect: Rect { x: 0.0, y: 0.0, width: 1.0, height: 1.0 },
            output: "o".into(), stacking: 0, state,
        }
    }

    #[test]
    fn comp_window_state_bits_decode() {
        let none = w(0);
        assert!(!none.focused() && !none.minimised() && !none.maximised() && !none.fullscreen());
        assert!(w(1).focused() && !w(1).minimised());
        assert!(w(2).minimised() && !w(2).focused());
        assert!(w(4).maximised());
        assert!(w(8).fullscreen());
        let all = w(15);
        assert!(all.focused() && all.minimised() && all.maximised() && all.fullscreen());
    }
}
