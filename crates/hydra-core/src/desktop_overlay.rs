//! Lifecycle of Hydra's interactive desktop panel. The host owns the windows
//! and runs commands in order. Passive notification cards have no focus here.

/// One running session and one game window. The host assigns a fresh ID on
/// restart or window replacement, even if the OS reuses the PID or handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetId(pub u64);

/// Identifies one attempt to open the panel, including across rapid reopens
/// on the same target. Keep one controller for the lifetime of the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub target: TargetId,
    generation: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// A verified, supported foreground game window.
    Game(TargetId),
    /// The host verified that the panel still belongs to a live target.
    Panel(Request),
    /// Includes unknown focus and ambiguous or unsupported targets.
    Other,
}

pub enum Event {
    Toggle,
    /// The hidden window is ready. Recheck the foreground before showing it.
    Ready(Request),
    FocusChanged,
    /// The panel's close button.
    Dismiss(Request),
    /// Game exit, window loss, host failure or feature shutdown.
    Cancel(Request),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Prepare(Request),
    Show(Request),
    /// Also cancels pending preparation. The game normally keeps the focus:
    /// `restore_focus` is for a platform that gave it to the panel. Revalidate
    /// ownership immediately before returning it, even then.
    Close {
        request: Request,
        restore_focus: bool,
    },
}

struct OpenPanel {
    request: Request,
    visible: bool,
}

#[derive(Default)]
pub struct Controller {
    panel: Option<OpenPanel>,
    generation: u64,
}

impl Controller {
    /// Supply fresh focus, not the sample from the original hotkey press.
    /// A late callback cannot show or close a different request.
    #[must_use]
    pub fn handle(&mut self, event: Event, focus: Focus) -> Option<Command> {
        let Some(panel) = &mut self.panel else {
            return match (event, focus) {
                (Event::Toggle, Focus::Game(target)) => self.prepare(target),
                _ => None,
            };
        };
        let request = panel.request;
        let game_focused = focus == Focus::Game(request.target);
        let panel_focused = panel.visible && focus == Focus::Panel(request);

        match event {
            Event::Ready(id) | Event::Dismiss(id) | Event::Cancel(id) if id != request => None,
            Event::Ready(_) if panel.visible => None,
            Event::Ready(_) if game_focused => {
                panel.visible = true;
                Some(Command::Show(request))
            }
            Event::FocusChanged if game_focused || panel_focused => None,
            Event::Toggle | Event::Dismiss(_) => self.close(request, panel_focused),
            Event::Ready(_) | Event::FocusChanged | Event::Cancel(_) => self.close(request, false),
        }
    }

    fn prepare(&mut self, target: TargetId) -> Option<Command> {
        self.generation = self.generation.checked_add(1)?;
        let request = Request {
            target,
            generation: self.generation,
        };
        self.panel = Some(OpenPanel {
            request,
            visible: false,
        });
        Some(Command::Prepare(request))
    }

    fn close(&mut self, request: Request, restore_focus: bool) -> Option<Command> {
        self.panel = None;
        Some(Command::Close {
            request,
            restore_focus,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Command::*, Event::*, Focus::*, *};

    const GAME: Focus = Game(TargetId(1));
    const OTHER_GAME: Focus = Game(TargetId(2));
    const FIRST: Request = request(1);
    const SECOND: Request = request(2);

    const fn request(generation: u64) -> Request {
        Request {
            target: TargetId(1),
            generation,
        }
    }

    fn close(request: Request, restore_focus: bool) -> Option<Command> {
        Some(Close {
            request,
            restore_focus,
        })
    }

    /// Feeds each event to one controller and checks the command it returns.
    fn replay<const N: usize>(steps: [(Event, Focus, Option<Command>); N]) {
        let mut controller = Controller::default();
        for (step, (event, focus, expected)) in steps.into_iter().enumerate() {
            assert_eq!(controller.handle(event, focus), expected, "step {step}");
        }
    }

    #[test]
    fn opens_only_on_a_game_and_returns_focus_on_dismissal() {
        replay([
            (Toggle, Other, None),
            (Toggle, GAME, Some(Prepare(FIRST))),
            (Ready(FIRST), GAME, Some(Show(FIRST))),
            (FocusChanged, Panel(FIRST), None),
            (Dismiss(FIRST), Panel(FIRST), close(FIRST, true)),
            (Toggle, Panel(FIRST), None),
        ]);
    }

    #[test]
    fn late_callbacks_cannot_affect_a_reopen_on_the_same_window() {
        replay([
            (Toggle, GAME, Some(Prepare(FIRST))),
            (Toggle, GAME, close(FIRST, false)),
            (Toggle, GAME, Some(Prepare(SECOND))),
            (Ready(FIRST), GAME, None),
            (Cancel(FIRST), GAME, None),
            (Dismiss(FIRST), GAME, None),
            (Ready(SECOND), GAME, Some(Show(SECOND))),
            (Ready(SECOND), GAME, None),
            (Toggle, Panel(SECOND), close(SECOND, true)),
        ]);
    }

    #[test]
    fn losing_focus_closes_without_restoring_it_or_reopening() {
        for focus in [Other, OTHER_GAME, Panel(SECOND)] {
            for event in [FocusChanged, Ready(FIRST)] {
                replay([
                    (Toggle, GAME, Some(Prepare(FIRST))),
                    (event, focus, close(FIRST, false)),
                    (Ready(FIRST), GAME, None),
                ]);
            }
            for event in [FocusChanged, Dismiss(FIRST)] {
                replay([
                    (Toggle, GAME, Some(Prepare(FIRST))),
                    (Ready(FIRST), GAME, Some(Show(FIRST))),
                    (FocusChanged, GAME, None),
                    (event, focus, close(FIRST, false)),
                    (FocusChanged, GAME, None),
                ]);
            }
        }
    }

    #[test]
    fn cancellation_is_idempotent_and_never_restores_focus() {
        replay([
            (Toggle, GAME, Some(Prepare(FIRST))),
            (Cancel(FIRST), GAME, close(FIRST, false)),
            (Toggle, GAME, Some(Prepare(SECOND))),
            (Ready(SECOND), GAME, Some(Show(SECOND))),
            (Cancel(SECOND), Panel(SECOND), close(SECOND, false)),
            (Cancel(SECOND), Panel(SECOND), None),
        ]);
    }
}
