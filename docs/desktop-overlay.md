# Hydra desktop overlay

**Proposal · 8 PRs · Windows and Linux.** Open a Hydra panel over a
windowed or borderless game with `Shift+Tab` and check this session, its
achievements, captures and friends while the game keeps running. PR 1 adds
only the [lifecycle controller](../crates/hydra-core/src/desktop_overlay.rs)
and its tests. Everything below that involves a host, input or UI is planned.

## Decisions

- **Separate window.** The panel is a transparent GPUI window, not the `Alt+H`
  [diagnostic panel](development.md). It never injects code into the game or
  turns on the in-game overlay. Exclusive fullscreen is out of scope for v1.
- **The game keeps the focus.** The panel takes only the mouse, so a game that
  pauses or mutes in the background goes on. While open, it frees a mouse the
  game confines to its window. The keyboard stays the game's: the shortcut and
  the dock's button close the panel, `Esc` doesn't.
- **A dock and floating menus.** Pills along the bottom open achievements, play
  time, captures and friends over a dimmed game. Menus are dragged by their
  title and reopen where they were.
- **Steam's shortcut.** `Shift+Tab` also reaches the game, and a game that runs
  with Steam's overlay opens both.
- **Verified focus only.** Share foreground evidence with screenshots, not their
  guesses: a sole launched game, a remembered PID or a recent frame proves
  nothing. Select games by `shop:objectId`.
- **One target per run and window.** The host maps a `TargetId` to a process
  start identity and retires it on exit or window replacement.
- **Commands run in order on the UI thread.** `Prepare` allocates a hidden
  window and `Ready` is the last check before `Show`. If showing fails, send
  `Cancel`. Drop late resources even when the controller returns no command.
- **Reuse existing services.** Keep one playtime clock, one shortcut dispatcher
  and one notification queue, with their concealment, cache and sound rules.
- **Wayland is opt-in by evidence.** Windows and Linux/X11 are required for v1.
  Enable only verified compositors; elsewhere keep normal notifications and give
  the reason in settings. A focus PID, portal shortcut or XWayland window ID
  alone is not enough.

## Review plan

Keep unfinished code unreachable from normal launches. Test platform changes
with a disposable game window first.

| PR | After | Change | Done when |
| --- | --- | --- | --- |
| 1 | — | Lifecycle controller | Reopens, focus changes and late callbacks replay without a display. |
| 2 | 1 | Strict foreground matching, bound to one run and window | Ambiguous owners are rejected, old callbacks cannot address a restarted game and screenshot results stay unchanged. |
| 3 | 2 | Default-off desktop mode and GPUI host with a fake window | Each resource closes once after a timeout, shutdown or failed show. Opt-outs and launch exclusions hold; disabled mode matches today. |
| 4 | 3 | Windows test surface: bounds and mouse input without activation | A marker follows the game across 100% and 150% displays, never the desktop or task switcher. Opening, clicking and closing never take the game's focus, and a confined mouse is confined again on close. |
| 5 | 4 | The same surface on X11, plus a Wayland capability probe | The PR 4 checks pass on X11, including reparenting, unmap and Wine. KDE, GNOME and wlroots have a support matrix; unsupported sessions create no surface or grab. |
| 6 | 5 | Opt-in shortcut, dock and floating menus, with the play time menu | One press is one toggle, without conflicts with `Alt+H` or `Alt+Shift+Tab`. The menus drag, stay inside the window and fit 720p, high DPI and long labels. Two games report distinct times; missing data is not zero. |
| 7 | 6 | Achievements, captures and friends menus | Offline, loading and empty states render. Achievement counts and concealed rows match the game page. |
| 8 | 7 | Passive cards in the existing queue, settings and rollout | Unlocks show with the panel closed and fall back only once. The release checks pass and disabling restores today's behavior. |

## Release checks

- Open, interact, resize, change displays and close on Windows and X11, windowed
  and borderless, with two games running and after a same-game restart.
- Crash, minimize, Alt+Tab or disable without a stranded window, input grab or
  automatic reopen. Test supported and denied Wayland sessions separately.
- Compare idle CPU, frame times and open latency with the feature off. Run no
  frame loop or process scan while closed.
- Roll back by cancelling requests without activation, releasing the shortcut
  and handing notifications to the fallback. Restore the launch policy on the
  next game start.
