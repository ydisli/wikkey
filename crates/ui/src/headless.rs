//! Runs an app's window without a screen and returns the picture: for checking looks and
//! for tests. Input is given as a list of steps applied one frame at a time.

use crate::canvas::{pt, Pixmap};
use crate::shell::{App, Host};
use crate::ui::{KeyPress, TextSystem, Ui, WindowId};
use std::rc::Rc;

pub enum Step {
    Move(f32, f32),
    Click(f32, f32),
    RightClick(f32, f32),
    Scroll(f32, f32, f32),
    Key(KeyPress),
    Text(String),
    /// Let time pass, in seconds, so animations finish.
    Wait(f32),
}

pub struct Screen {
    pub ui: Ui,
    pub host: Host,
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub dark: bool,
    time: f64,
}

impl Screen {
    pub fn new(text: Rc<dyn TextSystem>, width: f32, height: f32, scale: f32, dark: bool) -> Screen {
        Screen { ui: Ui::new(text), host: Host::headless(), width, height, scale, dark, time: 0.0 }
    }

    pub fn frame(&mut self, app: &mut dyn App, window: WindowId) {
        for _ in 0..4 {
            self.ui.begin_frame(self.width, self.height, self.scale, self.dark, self.time);
            app.frame(window, &mut self.ui, &mut self.host);
            let again = self.ui.end_frame();
            self.ui.input.settle();
            if !again {
                break;
            }
        }
        self.host.requests.clear();
    }

    pub fn step(&mut self, app: &mut dyn App, window: WindowId, step: Step) {
        match step {
            Step::Move(x, y) => {
                self.ui.input.mouse = pt(x, y);
                self.ui.input.mouse_in = true;
            }
            Step::Click(x, y) => {
                self.ui.input.mouse = pt(x, y);
                self.ui.input.mouse_in = true;
                self.frame(app, window);
                self.ui.input.pressed = true;
                self.ui.input.down = true;
                self.ui.input.clicks = 1;
                self.frame(app, window);
                self.ui.input.released = true;
                self.ui.input.down = false;
            }
            Step::RightClick(x, y) => {
                self.ui.input.mouse = pt(x, y);
                self.ui.input.mouse_in = true;
                self.frame(app, window);
                self.ui.input.right_pressed = true;
            }
            Step::Scroll(x, y, dy) => {
                self.ui.input.mouse = pt(x, y);
                self.ui.input.mouse_in = true;
                self.ui.input.scroll.y += dy;
            }
            Step::Key(k) => {
                self.ui.input.mods = k.mods;
                self.ui.input.keys.push(k);
            }
            Step::Text(t) => self.ui.input.text.push_str(&t),
            Step::Wait(seconds) => {
                let frames = (seconds * 30.0).ceil() as usize;
                for _ in 0..frames.max(1) {
                    self.time += 1.0 / 30.0;
                    self.frame(app, window);
                }
                return;
            }
        }
        self.frame(app, window);
        self.time += 1.0 / 60.0;
    }

    pub fn picture(&mut self, app: &mut dyn App, window: WindowId) -> Pixmap {
        self.frame(app, window);
        let w = (self.width * self.scale).ceil() as usize;
        let h = (self.height * self.scale).ceil() as usize;
        let mut p = Pixmap::new(w, h);
        p.clear(self.ui.theme.window);
        self.ui.render(&mut p);
        p
    }
}
