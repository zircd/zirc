//! Saying to the office's server while this app is in front of its person: meanwhile it
//! pushes nothing to their phones, as this app shows it, and keeps no direct message as
//! Activity, as the sidebar says it (the user's choice, 8 Dec 2026; [`Said::Front`]).
//!
//! In front is the window active, or the phone's app in the foreground, with the screen in
//! use: not locked, nor idle so long that the app goes away by itself. Said as it changes,
//! and again with each [`Chat::tick`], as the server takes an app that stops saying so as
//! gone.

use zirc_proto::push::Said;

use super::activity::to_pusher;
use super::{Chat, Line};

impl Chat {
    /// Whether the app is in front of the person, as the office's server is told.
    #[must_use]
    pub fn fronts(&self) -> bool {
        self.in_front && !self.out_of_use
    }

    /// Connected: nothing's been said to this server yet, by an id made up once for the app.
    pub(super) fn front_connected(&mut self) -> Option<Line> {
        if self.device.is_none() {
            let mut bytes = [0_u8; 8];
            if (self.random)(&mut bytes) {
                self.device = Some(
                    bytes
                        .iter()
                        .fold(String::new(), |id, byte| format!("{id}{byte:02x}")),
                );
            }
        }
        self.front_said = false;
        self.say_front()
    }

    /// The line saying whether the app is in front, when that changed since it last said.
    pub(super) fn say_front(&mut self) -> Option<Line> {
        let front = self.fronts();
        if front == self.front_said {
            return None;
        }
        let line = self.front_line(front)?;
        self.front_said = front;
        Some(line)
    }

    /// The line saying the app is still in front, while it is.
    pub(super) fn still_in_front(&self) -> Option<Line> {
        self.front_line(true).filter(|_| self.fronts())
    }

    /// The line saying whether the app is in `front`, to a server that may hear it: a
    /// connected one with read markers, which zirc's are, as Activity is asked of.
    fn front_line(&self, front: bool) -> Option<Line> {
        let hears = self.is_connected() && self.link.as_ref().is_some_and(|link| link.read_marker);
        let device = self.device.clone().filter(|_| hears)?;
        Some(to_pusher(&Said::Front { device, front }))
    }
}
