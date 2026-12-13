# Nested, DRM, and VM proofs

Part of [Running tests locally](../testing.md). For local build recipes and lane selection, see [CI lanes, local checks, and PR checklist](ci-lanes-and-checklist.md).

## Nested proofs

Each proof job builds the workspace, runs the nested compositor on a
private Xvfb (unless `DISPLAY` already works), drives it with real X input,
and writes frames, logs, and usually an `assertions.txt` into the
artifacts directory. A nonzero exit is a failure; the frames are for human
review. CI shellchecks each script before running it.

Every nested proof that starts a private bus, AT-SPI bus, IBus, PipeWire,
Xvfb or other helper daemons runs as one owned session in
`scripts/lib/tuna-proof-session` (#1082): the proof re-runs itself under
it (`--bus` gives it the private session bus `dbus-run-session` used to).
The helper is the subreaper of the session and marks every process with
`TUNA_PROOF_SESSION`, so daemons that detach (`ibus-daemon --daemonize`,
`dbus-daemon --fork`) stay findable. When the proof exits, passing,
failing or stopped by INT/TERM/HUP (forwarded to it, with
`TUNA_PROOF_SESSION_GRACE` seconds for its own cleanup), the helper stops
what is left by PID, never over a bus: everything but message buses, then
the remaining buses, then the private session bus, each with TERM, a
bounded wait and KILL. A process still alive after KILL fails the proof.
The gtk-shell proof also checks after its own cleanup
(`tuna-proof-session --check`) that nothing it started escaped it, and
fails naming what did.

Before starting, the helper runs `scripts/lib/tuna-proof-preflight`. It
reports session daemons that earlier proofs left running for this user
(processes whose run has ended, or orphaned buses, IBus, AT-SPI, PipeWire
and X servers carrying a proof's environment) and the user's inotify
instances against `fs.inotify.max_user_instances`. With fewer than
`TUNA_PROOF_INOTIFY_NEED` (32) free it refuses to start (exit 75) and says
what to stop: at the limit GIO has no file monitors, so the shell misses
new `.desktop` files and keyfile settings and gates fail for reasons
unrelated to the change under test.

Magnifier focus checks wait for the probe's focused entry to have allocated
widget bounds before comparing its GTK geometry with the live AT-SPI extent.
The OSK show/hide and lock checks wait for their asynchronous watcher to
record the corresponding transition before using its timestamp for timing or
no-remap assertions. These readiness conditions use the existing gate deadlines;
missing geometry or watcher transitions remain failures, not skipped assertions.

The native grid-drag cancellation proof holds the pointer button until both
the compositor reports cancellation and a fresh, complete, owner-bound AT-SPI
tree restores the normal page arrow without a drag preview. Widget removal
can invalidate a traversal while GTK processes cancellation; that snapshot
is rejected, and the existing five-second polling budget must still obtain
a valid tree. Persistent transport errors, wrong owners and incomplete trees
cannot satisfy the gate.

For folder-drag diagnosis, `just proof gtk-shell-proof --folder-dnd-only`
runs panel readiness and the same `G-FOLDER-DND` journey/assertions as the
full proof, then checks shell stability and exits. It creates a folder by
dragging one app onto another, opens it, and requires dragging the second
app onto the shade to remove exactly that app. This slice does not qualify
the rest of the GTK journey or installed-image behavior.

The three actual-GTK grid cases below are ordinary tests that skip unless
`TUNA_REQUIRE_GRID_ZOOM=1` admits them. The lane runs each one alone with
`--exact --include-ignored` and fails unless its pass marker appears, so a
skip cannot pass there.

The GTK CI lane also runs
`grid_animation::gtk_zoom_tests::actual_gtk_zoom_applies_all_properties_including_terminal_frame`
on its admitted test binary under private Xvfb/D-Bus with
`TUNA_REQUIRE_GRID_ZOOM=1`. It checks combined translation/scale/opacity
updates, including a frame jumping past the 200 ms folder ease, and
combined drag scale/fade updates. Each property is applied before deciding
whether to queue damage: a changed translation must not short-circuit the
scale or opacity writes, including on the last animation tick. This is
widget-state coverage, not a frame-scheduling latency guarantee.

The same admitted GTK binary also runs
`overview::gtk_page_dot_tests::actual_gtk_page_dot_samples_observe_stored_look`
under that admission flag. Its `grid-page-dots` output and receipt cover the
page indicator's actual stored scale/opacity through page, hover and pressed
updates. The per-frame page-dot trace reads these stored drawing properties,
not the requested setter inputs; it emits no sample for a disposed drawing.

The admitted `grid-tick-trace` case runs a real GTK frame clock and reads
Linux main-thread scheduler counters. With `TUNA_GRID_TRACE` only, page
ticks also retain frame-clock and monotonic timestamps, cumulative CPU/runqueue
counters and their deltas, per-thread accounting availability, and time spent
reading the observation. The proc handle is opened once per traced thread;
subsequent reads use a fixed stack buffer. Without tracing, no proc files or
clock observations are read. Unreadable, malformed, unpopulated (zero runtime
or timeslices), or regressing counters are explicitly unavailable, never guessed
zeros. A populated thread's runqueue wait can legitimately remain zero.

The matcher repeats these tick observations from the same log offset.
`run_delta_ns` includes shell work and prior observer/logging overhead.
`wait_delta_ns` measures runnable wait from populated, monotonic per-thread
`/proc/thread-self/schedstat` counters (`schedstat=available`), not the unrelated
`kernel.sched_schedstats` switch for extended scheduler statistics. The kernel's
[per-task proc implementation](https://github.com/torvalds/linux/blob/v6.8/fs/proc/base.c#L479-L495)
reads runtime and `CONFIG_SCHED_INFO` run-delay/timeslice counters; its
[accounting updates](https://github.com/torvalds/linux/blob/v6.8/kernel/sched/stats.h#L208-L292)
do not depend on that switch. No host-wide sysctl is changed for this observer.
Low CPU/runqueue deltas alone cannot identify a compositor, renderer, protocol
or presentation stall. These observations attribute callback gaps only within
their measured scope and do not replace the unchanged frame/dot coverage gate.

With tracing enabled, the grid window also records its GDK before-paint,
update, layout, paint and after-paint phases with monotonic/frame-clock times,
frame counter and native Wayland surface ID (explicitly unavailable on X11).
Handlers are attached only to the traced realized grid and disconnected on
unrealize. These are toolkit phase observations, **not** client protocol issue,
flush, callback receipt or presentation timestamps. Server-side request-arrival,
applied-commit, callback-drain and flush observations must establish those
separate boundaries before attributing a gap to compositor scheduling.
Compositor records use `tuna-grid-compositor:` and the same CLOCK_MONOTONIC
microseconds. `commit_arrival` is the server precommit hook after frame requests
have populated pending state, not their socket or client-issue time;
`commit_applied` reports current state, possibly including older callbacks.
`callback_drained` records actual callback identities removed by the unchanged
Smithay sender with before/after-send times. It establishes `done` queued,
not client receipt. Nested bind, render-finish, submit, no-repaint decisions and
client-flush boundaries retain their real outcomes. `tick_stage` records split
the loop between its pre-dispatch flush and repaint into named stages, each
with the compositor main thread's runtime, runqueue wait and timeslices, so a
stalled stage is classified as compositor CPU, runnable wait or off-CPU time.
Consecutive stage gaps include the preceding observer write, so they alone
cannot distinguish a blocked trace sink from the named operation. Attribution
run 41249875435 therefore bracketed snapshot serialization, write and rename
with direct `operation` clocks and checked scheduler-counter deltas, with no
trace output inside the measured interval. Serialization still has that direct
observer; file operations now belong to the snapshot worker rather than the
compositor thread.

Run 41227591692 (head e39b95b2) retained a real sparse switch: the shell's
callback monotonic gaps were 137.958/226.450 ms with only ~2 ms CPU and almost
no runqueue wait, while the compositor spent 106–112 ms between its client flush and
repaint and then queued `done` without flushing until the next loop wake
(~16 ms). The compositor now flushes the events a render queued on every
backend, as native sessions already did (regression:
`runtime::rendered_event_tests`).
This render-then-flush order also matches
[Niri's `refresh_and_flush_clients`](https://github.com/niri-wm/niri/blob/main/src/niri.rs#L825-L840).
Disabled tracing performs no observer clock reads, allocation or surface walks.

Run 41249875435's merge-source installed evidence
(`4850b19cdc70d3c217dd5e1c3082d090a190ab13`) then isolated the larger delay:
`controls/nested.log:693850` records `state_rename` taking 217.082 ms wall time,
0.510131 ms CPU and zero runnable wait; line 693738 records 209.122 ms wall,
0.460597 ms CPU and zero runnable wait. No logger write occurred inside either
measurement. Across 21,408 samples, write took at most 3.041 ms and serialization
at most 0.200 ms. This is filesystem blocking on the compositor's publication
path, not shell CPU, runnable starvation, or an attributed rendering fence.

`TUNA_COMPOSITOR_STATE` now uses one owned background writer with one replaceable
latest waiting body. It atomically publishes complete producer snapshots without
mixing clocks, geometry or actual `rendered_frames`; intermediate snapshots may
coalesce, but the unchanged frame/evidence floors still apply. Only successful
write-and-rename updates the worker's deduplication baseline. Failure is surfaced
by the worker and an unchanged body remains eligible on the next submission,
without an autonomous retry loop. Graceful shutdown drains the latest body and
joins the writer, so terminal publication does not require another input/tick
and no old writer can publish afterward. Real filesystem, concurrent reader,
failure, bounded-latest and shutdown regressions live in `state_snapshot::tests`;
the VM inventory consumer still fails closed on malformed JSON. No source-text
assertion substitutes for these behaviors.

The installed `journey` qualification intentionally checks out the pull-request
merge commit. Its companion receipt records that actual `git rev-parse HEAD`
alongside the pull-request head SHA, so merge-source installed evidence remains
distinct from the exact-head native GTK proof.
G-TRAY's absence check works the same way. After the probe item is killed,
an AT-SPI child of that item that is already unexported while the walk
reaches it (`No such interface`) means the item is still being torn down,
so the check observes again. The deadline is unchanged: 30 fresh
owner-bound observations, 0.5 s apart. An error anywhere else, or of another
kind, is still refused, and an item still showing or still being torn down
at the deadline fails.

`tuna-gtk-shell-proof` runs the whole session (the script, its private
buses and the nested session) in a fixed-offset `TZ` where it is about
15:00 local time when the proof starts (`scripts/lib/proof-session-tz.py`).
The screen-time day starts at 03:00 local time, as in GNOME. A proof that
crossed that boundary would reset the day's usage in the middle of a
wellbeing gate: a reached daily limit would turn Active and grayscale would
drop mid-bracket. The bracket checks themselves are unchanged.

| CI job | Command | Extra packages | What it asserts |
|---|---|---|---|
| `journey` | `scripts/tuna-journey --artifacts journey-artifacts` | `xvfb xdotool x11-apps scrot jq dbus`, Mesa EGL (`libegl1 libgl1-mesa-dri`) | Overview, search, launch from search, Escape, workspace switch, Alt+Tab; writes `assertions.txt` |
| `journey` | `scripts/tuna-release --allow-dirty --out package-artifacts && scripts/check-release-package package-artifacts/*.deb` | as above | The Debian package builds and passes its checks |
| `desktop-proofs` | `scripts/tuna-app-content --artifacts "$RUNNER_TEMP/app-content-artifacts"` | `python3-venv`; the script installs Playwright and Chromium itself | Chromium maps as a Wayland client, tiles with Super+Left, closes with Alt+F4; uploaded as `app-content-shots` |
| `desktop-proofs` | `scripts/tuna-scroll-proof --artifacts "$RUNNER_TEMP/scroll-proof-artifacts"` | `python3-venv` | Scroll-mode strip: Super+Shift+T, Super+R, Super+Shift+wheel column focus, gap geometry; uploaded as `scroll-proof-shots` |
| `gtk-shell` | `TUNA_REQUIRE_PAM_WRAPPER=1 scripts/tuna-gtk-shell-proof --artifacts gtk-shell-artifacts` | gtk4-layer-shell (`scripts/ci-install-gtk4-layer-shell`), `xwayland pipewire wireplumber at-spi2-core python3-pyatspi fonts-cantarell ffmpeg libpam-wrapper` and the GStreamer PipeWire plugins; see the job for the full list | GTK shell panel, calendar, quick settings, overview, notifications, lock and unlock, AT-SPI trees; writes `assertions.txt` |
| `gtk-shell` | `scripts/tuna-scale-proof --artifacts gtk-shell-artifacts/scale` | as above | The same session at 150 percent scale; writes `assertions.txt` |
| `gtk-shell` | `scripts/tuna-slow-portal-proof --artifacts gtk-shell-artifacts/slow-portal` | as above | On a dbus-daemon bus whose portal activation hangs, the shell owns `org.gnome.Shell` within 15 s (40 s on GTK before 4.17, whose GtkApplication always waits on the inhibit portal) and makes no GDK portal call; writes `assertions.txt` |
| `gtk-shell-smoke` | `TUNA_REQUIRE_PAM_WRAPPER=1 scripts/tuna-gtk-shell-proof --smoke-only --artifacts gtk-shell-smoke-artifacts` | as for `gtk-shell` | The merge queue's battery: bar, app windows, overview, lock and unlock through PAM; writes `assertions.txt` |
| `drm-smoke` | `scripts/tuna-drm-smoke --artifacts drm-smoke-artifacts` | `seatd jq ffmpeg kmod python3-evdev python3-gi gir1.2-gtk-4.0 gsettings-desktop-schemas acl`; run `scripts/ci-install-vkms` after `apt-get update` to ensure vkms for the running kernel | Hardware backend on the vkms virtual KMS device; needs `sudo` for `modprobe`, seatd, uinput and the card's seat ACL (`setfacl`, which a logind seat session would grant; the DRM lease device opens its own non-master fd) |
| `drm-smoke` | `scripts/tuna-idle-wakeups-proof --artifacts drm-smoke-artifacts/idle-wakeups --assertions drm-smoke-artifacts/assertions.txt` | as above, after `scripts/tuna-drm-smoke` (its vkms card and debug build) | Idle wakeup budget (#1542): a DRM session with `tuna-shell-gtk` left alone for 90 s, then every thread's voluntary context switches over 60 s; `tuna-compositor` and `tuna-shell-gtk` must each stay under 1 wakeup/s. `threads.txt` names the thread that broke it; appends D-IDLE-WAKEUPS to drm-smoke's `assertions.txt` |
| `drm-smoke` | `scripts/tuna-drm-dual --artifacts drm-smoke-artifacts/dual --assertions drm-smoke-artifacts/assertions.txt` | as above; Linux 6.19 or newer for vkms configfs (the job pins `ubuntu-26.04`) | Two connectors of a vkms configfs device: mirroring, disabling and kept layouts, workspaces on the primary only, the workspace slide per monitor, mixed fractional/integer scale, the screenshot UI's per-monitor screen selectors; appends to drm-smoke's `assertions.txt` |
| `hotplug` | `scripts/tuna-hotplug-stress --rounds 4 --out hotplug-artifacts` | as for `drm-smoke`, plus `libpam-wrapper colord pipewire wireplumber gstreamer1.0-pipewire gstreamer1.0-tools xdg-desktop-portal-gnome`; Linux 6.19+ for vkms configfs (the job pins `ubuntu-26.04`) | Connector hotplug on vkms: outputs, window re-homing, a full unplug, lock, colord and screencast gates (see [Output hotplug storm](#output-hotplug-storm)); writes `assertions.txt` |

The `desktop-proofs` app content and scroll-mode strip proofs download
Playwright and Chromium into a temporary venv on every run, so they need
network access. In CI they reuse the grid-cancel comparison's fixed build
(`CARGO_TARGET_DIR`, which both scripts honor).

`G-GRID-PAGE-ANIM` keeps the raw frame and page-dot trace in `nested.log`
and the matcher's combined output (including mismatch stderr) in
`grid-anim-samples-{next,off,next-again}.txt`. On mismatch the proof also
prints that output and its actual artifact path to stderr, without changing
the assertion or its exit status. The `gtk-shell` upload retains these files
at its root. In the `journey` job the installed GTK proof writes them under
`package-artifacts/installed/controls` (`tuna-deb-installed-proof`); the
always-run artifact preparation also copies just these diagnostics into
`journey-shots/installed-controls`, including on an early proof failure.

Each animated-switch report also gives the source byte offset, intermediate
page/dot counts against the unchanged minimum of two, the largest logged
frame-clock gap, repeated frame times, and maximum error against GNOME's
curve. This distinguishes missing intermediate samples from wrong sampled
positions; **either still fails**. Two zero-time records are normal:
initialization and the first tick. A sparse callback trace alone cannot
attribute a gap to shell work, compositor delivery, runner scheduling or
presentation. Correct sampled endpoints are not proof of smooth presentation.
The shared `Zoom::set_look` setter does control page-dot drawing, so its
combined scale/opacity fix is required for accurate indicators; it does not
control the pager's frame callback cadence.

**Start `tuna-gtk-shell-proof` from a fresh artifacts directory.** The
script points `XDG_STATE_HOME` at `gtk-shell-artifacts/state`, and the
shell keeps its state, notification history included, under
`$XDG_STATE_HOME/tuna-shell`. A reused directory carries the previous
run's history into the next one, so the notification stages no longer
start from an empty list. Remove it first:

```sh
rm -rf gtk-shell-artifacts
TUNA_REQUIRE_PAM_WRAPPER=1 scripts/tuna-gtk-shell-proof --artifacts gtk-shell-artifacts
```

`--notify-lock-only` stops after panel readiness and runs just the
lock-screen notification, screen wake, media player, notification sound,
disabled-app restore, banner expansion and date-menu media gates
(G-NOTIFY-LOCK, G-NOTIFY-LOCK-PIXELS, G-NOTIFY-LOCK-PUSH,
G-NOTIFY-LOCK-LIVE, G-NOTIFY-WAKE, G-NOTIFY-LOCK-MEDIA, G-NOTIFY-SOUND,
G-NOTIFY-RESTORE, G-NOTIFY-EXPANDED, G-NOTIFY-CALENDAR-MEDIA); it needs
pam_wrapper to unlock. The proof's `canberra-gtk-play` stand-in records
every event sound the shell asks for in `canberra-calls`, and
`tuna-mpris-player-stub.py` is the media player.
The restore gate opens the real message-tray binding after retaining the
long-word redaction-test notifications in history. Card text must wrap at
character boundaries when needed, and collapsed groups must measure only
their visible page horizontally, so hidden expanded content cannot force
the date popup wider than the nested output.
The full proof expands wellbeing banners with the real Super+N binding
before pressing Take, Delay or Skip: non-critical notices open collapsed
and keep their action rows hidden until the user expands them.

The full GTK proof's media callback barrier waits at most 25 seconds:
one key can execute four serialized `wpctl` subprocesses with five-second
production timeouts, plus callback dispatch. It still requires accepted
tokens to finish successfully and the actual scheduler to be idle; a
fixture volume write alone never proves completion.
The power-save proof admits both dim and undim after live idle-brightness
writes finish: only the explicit pending-transaction reply waits, for at
most ten seconds. Other errors still fail immediately, and exact backlight
readbacks remain required before blanking and fixture teardown.

`--sound-alerts-only` runs just the bell and sound-feedback gates after the
session starts (`just proof gtk-shell-proof --sound-alerts-only`):
G-VISUAL-BELL (a real xdg-system-bell client; host pixels of the frame and
whole-output flashes, none with `visual-bell` off, the original pixels after
every case; `bell-window-system` only with `audible-bell` and
`event-sounds`), G-X11-BELL (an X11 client's `XkbBell` through Xwayland, the
same policy, Mutter's 100 ms repeat drop), G-XSETTINGS-SOUNDS (the
distribution gsd-xsettings owns XSETTINGS and publishes
`input-feedback-sounds` as `Net/EnableInputFeedbackSounds`) and
G-QS-VOLUME-FEEDBACK (a real drag of the quick-settings volume slider sounds
once at its end, a scroll once, a playing sink or `event-sounds` off never).
The feedback gate first makes the built-in sink, the one the fixture can
idle, the default again: the full proof's G-QS-SOUND-MENU leaves the HDMI
output selected. Its scroll is one wheel notch through the compositor's proof
input, because the nested winit backend turns an `xdotool click 5` into two
notches (button press and release).
A `canberra-gtk-play` stand-in logs every event sound to `canberra-calls`;
none of these gates plays or captures audio.
The `gtk-shell` CI job runs this focused slice before the full shell proof,
so an unrelated earlier full-shell gate cannot prevent sound qualification.
Its `sound-alerts/` artifacts and the retained `bin/examples/tuna-bell-client`
belong to the same exact PR head as the compositor and shell binaries.

The bell timeline presents each 50 ms leg's endpoint before reversing,
including when a frame arrives late, as Mutter's Clutter timeline does.
Deterministic bell tests cover delayed samples and a first frame after the
nominal flash lifetime; the host-pixel coverage and intensity gates remain
unchanged.

The full GTK proof's media callback barrier waits at most 25 seconds:
one key can execute four serialized `wpctl` subprocesses with five-second
production timeouts, plus callback dispatch. It still requires accepted
tokens to finish successfully and the actual scheduler to be idle; a
fixture volume write alone never proves completion.

`scripts/tuna-drm-smoke` loads a kernel module and starts seatd as root.
Run it in a VM or a disposable machine rather than your desktop session.
The Ubuntu setup helper first checks whether vkms is already installed for
`uname -r`, then checks the matching `linux-modules-extra` and `linux-modules`
package candidates if needed. For example, Ubuntu's
[7.0.0-1017 Azure modules package](https://packages.ubuntu.com/noble-updates/amd64/linux-modules-7.0.0-1017-azure/filelist)
includes vkms without a separate extra-modules package. No usable candidate
or a still-missing module fails setup, and package installation errors are
fatal. Module loading and the real vkms device and presentation assertions
remain mandatory in the smoke test.

`D-INPUT-AT-STARTUP` (P-IN-04) creates a uinput mouse before the main
session's compositor starts (`scripts/lib/drm_input_startup.py hold`) and
requires it among the compositor state's `input_devices` within 10 s of
the launch, while nothing produces input. libinput queues the devices
already present when the compositor assigns its seat without making its
fd readable; the compositor drains that queue on the loop's first
dispatch and after every session resume
(`crates/compositor/src/drm/input_drain.rs`). Before that, devices present
at login were added, and got their settings, only at the first input or
hotplug: drm-smoke's sessions without input hotplug reported
`input_devices` `[]` throughout.

The smoke test also drives real libinput with uinput devices (ADR 0008),
so it needs `python3-evdev` and the GTK 4 PyGObject client packages the
CI job installs. `D-TABLET` emulates a Wacom Cintiq 22HD
(`scripts/lib/tuna-uinput-tablet.py`). `D-TOUCHPAD-SWIPE` (P-IN-02)
emulates a Synaptics TM3053-004 clickpad as the kernel's rmi4 driver
creates it (`scripts/lib/tuna-uinput-touchpad.py`, the capabilities of
libinput's `litest-device-synaptics-rmi4.c`). The kernel timestamps its
finger motion and libinput classifies it as a touchpad and turns it into
pointer motion, two-finger scrolling, `LIBINPUT_EVENT_GESTURE_SWIPE_*`,
pinches and holds.
The phase then checks GNOME 51's swipe trackers against the compositor
state: up and down open and close the overview, which follows the held
fingers; left and right switch workspace; a slow half swipe settles
back; a short fast flick completes; a long swipe from the desktop stops
at the window picker, and from the picker the swipe follows into the app
grid (the shell's grid surface maps and eases on release) and back; in
the open overview, with four fixed workspaces (mutter's schema is
compiled in when the host lacks it), a sideways swipe scrolls the
workspaces under the fingers and a fast flick settles two or more on;
four fingers are the shell's too; scrolling, and no swipe, reaches a GTK
4 client; turning natural-scroll off reverses the gestures; and the
swipe follows under reduced motion and with animations off.
`D-TOUCHPAD-PINCH-HOLD` uses the same session: two resting fingers reach
the GTK 4 client as a hold, and two- and three-finger pinches reach it
with their finger count and a growing scale. The shell takes neither, as
in GNOME 51. The emulator also runs on its own and reads commands
(`down N`, `move DX DY MS`, `spread D MS`, `hold MS`, `up`,
`swipe N DX DY MS [PAUSE]`, `scroll`, `pinch N D MS`, `tap`, `click`)
on stdin, in millimetres and milliseconds. Other phases can import `create_touchpad()` from it.

After the smoke test the drm-smoke job runs `G-SCROLL-PARITY`
(`scripts/tuna-scroll-parity-proof`): through uinput, the FTCS0038 I2C
clickpad of the owner's laptop, a wheel mouse and a high-resolution wheel
mouse (`scripts/lib/tuna-uinput-scroll.py`) scroll a fullscreen probe
window (`scripts/lib/tuna-axis-probe.c`) that logs every `wl_pointer`
scroll frame. The run is compared with Mutter 51 given the same devices
and scrolling, `tests/gnome-reference/scroll-reference.json`: sources,
value120, distance per value120, `axis_stop`, relative direction, one
frame per libinput event, and the touchpad distance as a gain over what
`libinput debug-events` reports, which keeps it independent of the host's
libinput version. To capture the reference again, with podman and the GNOME
51 reference image: `scripts/tuna-scroll-parity-proof --compositor mutter
--write-reference tests/gnome-reference/scroll-reference.json` (Mutter runs
as a native display server on the vkms card through
`tests/gnome-reference/scroll-logind.py`).

`D-POINTER-SETTINGS` retains its uinput mouse, trackball, pointing stick and
touchpad across a native compositor restart, then reads every device's
libinput configuration again without motion or another hotplug. In
[CI run 41175449190](https://github.com/tuna-os/tuna-desktop/actions/runs/41175449190/job/124476667615),
defaults, live changes and replug passed with libinput 1.25, but the restarted
session published an empty device list. Seat assignment queues startup device
additions before the polling fd necessarily becomes readable; native setup
now consumes those additions through the same configuration path as hotplug,
without dispatching input or consuming a pending non-addition event. See
[libinput's event queue API](https://wayland.freedesktop.org/libinput/doc/latest/api/group__base.html).
The pointer launcher also closes the inherited emulator FIFO writer (FD 7),
so a running restarted compositor cannot prevent emulator EOF during cleanup.
`scripts/tests/test_ci_install_vkms.py` contains launcher descriptor and
coldplug/restart contract regressions; these do not qualify native device
behavior. [CI run 41193585314](https://github.com/tuna-os/tuna-desktop/actions/runs/41193585314/job/124520435500)
passed the unchanged arrival, live, replug, restart and reset gates with
libinput 1.25. The subsequent hot-corner proof requires
`gsettings-desktop-schemas` for `org.gnome.desktop.interface`; the DRM lane
installs that package explicitly alongside the Hebrew locale and GTK translations.

At source `cabda3ce35683a093603278e37c96b3c254ec9fd`,
[native CI run 41212048699](https://github.com/tuna-os/tuna-desktop/actions/runs/41212048699/job/124573106333)
again passes defaults, live keys, replug, restart and reset on libinput 1.25.
That library qualifies custom acceleration and the timeout drag-lock fallback,
not sticky drag lock or the configurable typing timeout.

A separate **headless production-consumer** receipt at that source qualifies
the newer calls against privately staged
[libinput 1.31.0](https://gitlab.freedesktop.org/libinput/libinput/-/tree/1.31.0),
commit `659967488e1e66d7fb7210c6b86860c8e1e5bed4`. A small Rust consumer includes
the production `crates/compositor/src/drm/libinput.rs` unchanged (SHA256
`e46829cf007bced49018b9b67e746c5b31a5b1df18392215acbab33488aad6b2`) and calls
`apply` and `device_state` on a private libinput path context with ephemeral
uinput mouse and RMI4 touchpad devices. Both devices accept a custom curve,
fall back to the device profile when libinput rejects negative speeds, accept
Mutter's step-zero fallback curve, and restore their original profiles on
reset. The touchpad reads back **sticky** drag lock and typing timeouts
**500 → 1500 → 500 ms**, with availability required rather than skipped.
The consumer exits 0 and retains `/proc/self/maps`, confirming the loaded
private `libinput.so.10.13.0` (SHA256
`262a263bb6f9347fd4766fdc9ef0aea6425d70c6a32538135a37c7b548332f29`).
The source/binary identities, consumer source and lockfile, observations and
stderr are retained in
`tuna-915-cabda3ce-libinput131-headless-evidence.tar.gz` (SHA256
`1f74b79e4bf631101e4f1dbca0d2996ae68eec3e011cd9bd68a5df8e5c146311`).
Only generated Python caches dirtied the checkout during this receipt; tracked
sources were unchanged. Devices are closed in `finally`; no host library,
kernel or udev policy is installed or changed. This is an emulated,
headless consumer test, **not** a new native graphical session, installed-image
qualification, physical-device test or timing measurement.

The next [native run 41202327855](https://github.com/tuna-os/tuna-desktop/actions/runs/41202327855/job/124540485483)
again passed all pointer-settings gates, then failed `D-HOT-CORNER` parking:
all six relative-motion events arrived, but the final pointer was
`[400.0,460.0]` instead of `[60,60]`. The native input callback was copying
the window manager's stale position back into DRM after each event while
per-frame motion was still queued, losing accumulated relative motion.
Like the tick path, the callback now reconciles DRM to the manager only
after the queue drains; until then DRM retains the accumulated position.
The six uinput commands, exact parking assertion, and pressure gates remain
unchanged, without a timing delay workaround. The native script regressions
cover the callback/tick ownership guards and preserve that parking sequence.
[Native run 41207208893](https://github.com/tuna-os/tuna-desktop/actions/runs/41207208893/job/124563361107)
then passed the exact parking assertion and the full left-to-right
`D-HOT-CORNER` pressure, sliding, held-barrier and fullscreen checks at scale 1.25.

That run next exposed an RTL-only fixture error after its opposite-corner
negative control. The pointer reached `[758,55]`, with 132 relative-motion
events delivered, RTL enabled, the overview closed and two prior successful
pressure ripples. The negative control starts at y=5, but pushing upward
against the unguarded top-left clamps to y=0. Its return route incorrectly
added only 55 px while requiring y=60. The route now explicitly checks y=0
after pressure and moves 60 px down; the exact final-position assertion,
negative control and remaining pressure gates are retained. A shell-route
regression covers this mirrored/clamped arithmetic without timing sleeps.
Fresh native evidence is still required for that RTL route correction and
the remainder of the DRM lane.

`D-OVERVIEW-EXIT` starts a session in the overview, as a GDM login does,
and presses Escape once on an emulated USB keyboard
(`scripts/lib/tuna-uinput-keyboard.py`, `tap KEY...` on stdin). After
that it sends no input. `GNOME_SHELL_SLOWDOWN_FACTOR=4` stretches the
250 ms exit to one second, past the 500 ms that display-rate ticks
outlive an input event. The exit must therefore draw its own frames until
it settles. The frame counter must then hold still, and the kernel's
scanout, read with ffmpeg `kmsgrab`, must be the settled desktop: one
colour below the top bar, with no workspace card and no overview
backdrop. This rules out a DRM-side stall behind the part-way card in the
VM journeys' frame 06. Those frames come from the QEMU VNC console, which
can keep stale pixels for page-flipping virtio-gpu guests (QEMU's
"ui/vnc: recover a job dropped by vnc_abort_display_jobs()").

`D-KEYBOARD-LEDS` (P-IN-09, #1619) uses the same session's emulated
keyboard. The keyboard declares Num, Caps and Scroll Lock LEDs, and the
emulator's `leds` command reads them back from the kernel (`EVIOCGLED`).
The gate presses Caps Lock and requires the LED to light: libinput's
`led_update` from the compositor is the only writer. It then plugs in a
second keyboard (`plug`), which must arrive with Caps Lock lit while the
first stays lit. When a keyboard connects, the kernel's console handler
resets every keyboard's LEDs to the text console's state, so the
compositor relights all of them. Caps Lock pressed on the second keyboard
(`tap2`) must then darken both, because one seat XKB state is shared.
While it runs, the emulator turns the text console's keyboard off
(`K_OFF` on `/dev/tty0`), as logind does for a graphical session's VT.
Otherwise the console would also take the emulated keys and light the LEDs
itself through the `kbd-*` LED triggers. Without the fix, the first step
fails with the LED dark, as on himachal.

`scripts/tuna-drm-dual` is the two-output leg the `drm-smoke` job runs
after the smoke test. It creates a vkms configfs device (`tuna-dual`,
Linux 6.19 or newer) with two connected CRTC/connector pipes, A and B,
and runs `tuna-compositor --backend drm` on it with the GTK shell, a
uinput keyboard and mouse and undecorated GTK 4 clients that report
their frames, surface scale and pointer motion. The kernel side is read
with KMS GET ioctls by `scripts/lib/drm_kms_readback.py` (each
connector's CRTC, mode, `ACTIVE` and framebuffer), never from the
compositor. Its checks live in `scripts/lib/drm_dual.py`, whose unit
tests (`scripts/tests/test_drm_dual.py`) also feed each check what the
old behaviour produces:

- `D-MIRROR-DISABLE` (P-DS-02): A and B enumerate side by side on their
  own CRTCs; `ApplyMonitorsConfig` mirroring them lights both CRTCs in
  one mode, disabling B leaves it connected but on no enabled CRTC while
  A scans out, and extending again relights B;
- `D-LAYOUT-KEEP` (P-DS-02): a persistent mirror, then a persistent
  disable, each kept with Enter on the shell's "Keep these display
  settings?" dialog, land in `tuna/monitors.xml`, and the next session
  starts mirrored, then with B off, in the kernel;
- `D-WORKSPACES-PRIMARY` (P-WM-08): with `workspaces-only-on-primary`,
  Super+Page_Down hides A's window (throttled frame callbacks) while B's
  stays on the active workspace and keeps drawing; with the key false
  both hide; a window Alt-dragged from B onto A stays on the workspace
  it was carried on. Client frame rates (a shown window at least 10/s,
  a hidden one at most 3/s against the compositor's 995 ms hidden-frame
  interval) are counted from the clients' heartbeats over 3 s starting
  1.5 s after each switch ends, past the callbacks owed from the slide;
- `D-WORKSPACE-SLIDE-MULTI` (P-AN-05): with the pointer on B,
  Super+Page_Down slides A alone. `drm_kms_readback.py --sample` reads
  each CRTC's scanned-out framebuffer every 4 ms, so page flips are the
  kernel's frame clock: A flips through the slide while B keeps its
  framebuffer (nothing repainted or bled onto it), the compositor's
  in-flight slide crosses A's width plus GNOME's 100 px spacing rather
  than the whole desktop, and the switcher popup stays on A, the
  primary. With an animating GTK client on B, B's flip rate during A's
  slide stays at least 80 percent of its rate before it;
- `D-SCALE-MIXED` (P-SY-03): a GNOME `monitors.xml` gives A a fractional
  scale and B scale 2 in the smallest mode Mutter allows both in; a GTK
  window Alt-dragged to span them gets B's scale over
  `wp_fractional_scale` when it overlaps B most and A's when it overlaps
  A most, and its pointer events carry the compositor's logical pointer
  position each time;
- `D-SCREENSHOT-KEYS-MULTI` (P-SY-10): with A at scale 1 and B at scale
  2, a marker client painted magenta on B and the pointer on B, Print and
  C (Screen) map one `tuna-screenshot-ui` layer over each monitor; Enter
  saves A (GNOME 51 checks the primary's screen selector, not the
  pointer's monitor); Right twice (no wrap-around) then Enter saves B
  alone at its physical mode size with the marker in it; the next opening
  keeps B; Left then Escape saves nothing, and the next Enter saves A.
  Captures land in the leg's `pictures/` (`XDG_PICTURES_DIR`) and are
  kept as `shot-<step>.png`. Its unit tests reject the old single-overlay
  shapes: one overlay over either monitor only, and a Screen capture that
  is the primary's frame whatever Right selected, B in logical pixels, or
  the whole desktop.
- `D-LID-DOCKED` (P-SY-02): with A as the built-in panel
  (`TUNA_PROOF_BUILTIN_CONNECTOR`) and a uinput lid switch, closing the
  lid turns A's CRTC off in the kernel and leaves B alone at the origin
  as the primary; opening it relights A with B to its right again, as
  Mutter does on `lid-is-closed`. The leg holds a root logind
  `handle-lid-switch` block inhibitor first (always honoured, unlike
  `LidSwitchIgnoreInhibited`'s high-level locks) and refuses to close the
  lid unless logind lists it, so the runner is never suspended.

On a kernel without vkms configfs the leg fails with the running kernel
named; `scripts/tuna-drm-smoke` alone still runs there.

The leg points the kernel's core pattern at a private directory for its
run and restores it after. A process that dies by signal (the shell
restarting with no Rust panic, say) leaves
`backtrace-<pid>-<executable>.txt` in the leg's artifacts: gdb's
backtrace of every thread, the crashing one also printed in the job log.
The cores themselves are deleted.

Private colord startup failures in `D-COLORD` retain `colord-startup.txt`:
the intended user/group, private bus and binary identity, boundary markers
before namespace creation, tmpfs mount, privilege drop and daemon exec, the
actual mounted store ownership/mode, and wrapper/supervisor/child PIDs.
When the wrapper has exited (its world-readable `/proc` entry is gone or a
zombie; never an unprivileged `kill -0`, which a live root-owned sudo wrapper
answers with EPERM), the harness waits once and retains its exact shell
status separately from the supervisor's observed child status. A status
above 128 includes a possible signal mapping, not an assertion of cause.
Otherwise readiness still fails at the unchanged 30-second deadline, after
writing the same receipt.
`colord.log` contains only the daemon's original stdout/stderr;
`colord-launch.log` contains launcher errors. Failure receipts also include
bounded raw kernel journal/ring-buffer output with reader statuses (including
permission/unavailability errors). These records do not diagnose an OOM or
authentication failure by themselves; ring-buffer output can predate startup.
The real private-bus readiness assertion remains mandatory, without restart,
store permission changes or an authentication bypass.

The startup boundary regression tests use fake sudo/unshare/mount/setpriv
and daemon commands, not a real privileged mount:
`python3 -m unittest discover -s scripts/tests -p test_colord_startup.py`.

## Native Orca speech proof

The `orca-speech` CI job builds Ubuntu Orca with Tuna's package-owned password
feedback correction before running the unchanged `scripts/tuna-orca-speech-proof`.
It uses the canonical `tuna-os/tunaos-packages` factory at immutable commit
`01d74f3c354fe8219ccf21acd4122273b6984588`, in a fresh `RUNNER_TEMP` checkout
with full history for the recipe's `SOURCE_DATE_EPOCH`. Native APT installs the
built `orca_50.3-0ubuntu0.1+tuna1_all.deb`; there is no published-package fallback.
The existing `orca-speech` artifact retains `native-orca-factory.log` and
`native-orca-package.txt` (factory commit, source epoch, DEB SHA-256, installed
version and application-script package ownership). This is nested speech-proof
evidence, not package or image qualification.

The same job runs `scripts/tuna-greeter-proof --orca-only` (G-GREETER-ORCA,
[greeter.md](../greeter.md)) on that Orca with the same speech-dispatcher capture,
into `orca-speech-artifacts/greeter`; the gtk-shell job's Orca 46 cannot run it.

This factory revision includes the executable-mode fix from
[`tunaos-packages#960`](https://github.com/tuna-os/tunaos-packages/pull/960).
The workflow executes the runner directly through `env`; the factory tracks
that entry point as `100755` and tests direct execution with Bats.
The previous pin, `c0998b94bd7b4fbc67360c239e439de6debf539b`, tracked it as
`100644`, so native builds stopped with exit 126 before any speech proof.

## Marlin VM lane

The `marlin-vm` job (#68) boots the real TunaOS Marlin image with Tuna Desktop
installed and checks that the display manager logs into the Tuna Desktop
hardware session. A CI-only guest service probes the calendar and portal
on the test user bus; the runner reads the serial log and takes QMP
screendumps from outside.

The paired native GNOME/Tuna reference consumers separately bind the original
compositor's open DRM character devices to their actual PCI ancestor and QMP
topology. The graphics driver's name comes from the read-only kernel
`DRM_IOCTL_VERSION` query on that same character device, not from its sysfs
parent's `driver` link: the latter can correctly name the `virtio-pci` bus
driver rather than the DRM `virtio_gpu` driver. Missing, changed, non-DRM or
malformed device observations fail admission; the required virtio GPU,
connected output and preserved PCI checks remain unchanged.

1. It builds `packaging/marlin/Containerfile` (Marlin GNOME 51 plus the
   Tuna Desktop Arch package from `arch-package`) with rootful podman. On top of
   that it builds the CI-only layer `packaging/marlin/vm-lane/Containerfile`.
   This layer adds a `tuna-test` user and turns on GDM automatic login
   into "Tuna Desktop (preview)". It also sends the kernel console and the
   journal to `ttyS0`. The shipped image does not get these changes.
2. It runs `bootc install to-disk --via-loopback --generic-image` from
   that image to write a 20 GB raw disk.
3. `scripts/tuna-vm-lane --disk disk.raw --out vm-lane-artifacts --boots 5` boots
   the disk in QEMU/KVM with OVMF firmware and virtio-vga at 1280x800.
   It writes these assertions to `assertions.txt`:

| ID | What it asserts |
|---|---|
| `V-DRM` | The serial journal has `tuna-compositor: drm: output ...`, so the compositor lit an output on the DRM/KMS backend |
| `V-SHELL` | `tuna-shell-gtk: keybindings:` appears and shell supervision never logs `BudgetExhausted` |
| `V-PANEL` | The session opens on the overview, where the panel is transparent. After Escape, a screendump shows a pure black strip at y=5 across at least 90 percent of the width (the top panel) over a desktop that is not one flat color |
| `V-NOPANIC` | No `panicked` anywhere in the serial log |
| `V-NO-UPDATER` | The test layer's masked updaters (uupd and its timer, bootc's and podman's auto-updaters) never started, uupd's failure notifier never ran, only vetted timers armed or fired, and the serial journal shows no updater or update notification, so no gate depends on the time of day ([vm-lifecycle.md](../vm-lifecycle.md#no-updater-during-the-lane)) |

The lane retains plymouth and makes five pristine snapshot boots. Tuna Desktop
explicitly registers its ready session and display with GDM instead of
relying on GDM's delayed fallback. Every boot must retain DRM ownership
and show the panel. Earlier tests disabled plymouth after a greeter stole
DRM master about ten seconds after autologin; the repeated gate now tests
that startup path directly.

Additional gates are `V-GDM` (explicit registration, no session pause),
`V-CALENDAR` (CalendarServer responds), `V-PORTAL` (portal Settings responds),
`V-PORTAL-SCREENSHOT` and `V-PORTAL-SCREENCAST` (the portal frontend exports
both interfaces, so `tuna-portals.conf` routes them to a working backend),
`V-LOCK` (the final tour observes unlocked → locked → unlocked), and
`V-REPEAT` (all five boots pass). Earlier boots keep their own artifacts
under `repeat-NN/`; `repeat-manifest.json` records every boot, while the
root `assertions.txt` aggregates results for the parity ledger.

The installed strip gate validates both PNG and PPM pixels against the same
owned window geometry. A transient obstruction or an unpresented frame may
retry for at most 10 seconds, within the existing 120-second strip deadline.
The first rejected image pair is retained as `*-not-ready.{png,ppm}`; the
receipt records capture attempts. Window identity/geometry drift, malformed
images and QMP failures remain terminal. A retry never qualifies pixels from
the rejected frame or claims presentation latency.

The distribution matrix leg then boots the same disk once more with
`scripts/tuna-vm-lane --app-integration` into
`vm-lane-artifacts/app-integration/`. That boot gives virtio-vga a second,
initially disconnected scanout (`max_outputs=2`) and exposes QEMU's D-Bus
display (`-display dbus`) on a private bus, so the lane can plug, resize and
unplug the second head with `org.qemu.Display1.Console.SetUIInfo`, which is
real DRM connector hotplug in the guest. Guest fixtures
(`packaging/marlin/vm-lane/tuna-vm-picker`, `tuna-vm-introspect-watch`,
`tuna-vm-sandbox-client` packaged as the Flatpak `org.tuna.VmSandbox` in a
local repository, and the root probe `tuna-vm-app-integration`, reached
through `tuna-vm-lifecycle app-*`) only launch clients and read state; every
click and key is QEMU input.

| ID | What it asserts |
|---|---|
| `V-XWAYLAND` | Runs first. No Xwayland process and no X11 readiness before any X11 client, with the X display already reserved; a `GDK_BACKEND=x11` GTK 4 app (the picker's X11 caller, unarmed) then starts Xwayland on demand, the session's systemd user environment publishes the reserved `DISPLAY`, and its X11 window maps, takes focus and receives a real key and click (`app-integration/xwayland.json`) |
| `V-PICKER` | For an X11 (`GDK_BACKEND=x11`) and a native Wayland GTK 4 caller, each opening the installed GNOME FileChooser portal (Nautilus) through its own parent handle: the caller is allocated its requested 1100x700 (the X11 caller, with no title bar of its own, is framed by `tuna-x11-frames` and its managed rectangle is that size grown by the frame's `_NET_FRAME_EXTENTS`); for OpenFile and SaveFile, cancel (Escape) and accept (type-ahead and Enter), the dialog maps as the focused transient child of the caller, horizontally centred on it; a click on the exposed parent is blocked; the portal answers 1 with no URI or 0 with the chosen file (SaveFile's file is then written by the caller); focus returns to the caller and a real key and click reach it; an unrelated bystander app receives nothing |
| `V-PICKER-LOCKED` | For the same X11 and native Wayland callers, with the Nautilus OpenFile dialog open as the focused modal child, the owner's `loginctl lock-session` locks the session; a real pointer click on the exposed parent and a real key reach neither the caller nor answer the picker; after `loginctl unlock-session` the same dialog is still the only focused modal child of the caller, Escape answers 1 with no URI, focus returns to the caller and a real key and click reach it. Multi-output, scale and Flatpak document-grant journeys remain under #404 |
| `V-INTROSPECT-SCREEN` | A session-bus client subscribed to Introspect `PropertiesChanged` sees `ScreenSize` equal the union of Mutter `GetCurrentState` logical monitors initially (1280x800), after hotplugging a 1024x768 second head, after rotating it 90° through `ApplyMonitorsConfig`, and after unplugging it, with no notification that repeats an unchanged size |
| `V-MULTI-OUTPUT` | During V-INTROSPECT-SCREEN's hotplug: with two outputs the compositor's snapshot shows GNOME 51's one top bar across the primary output and none on the new one (GNOME's `layout.js` keeps `panelBox` on the primary monitor); a GTK window fullscreened on the new output's connector (`tuna-vm-desktop-gates --window placed`) fills it; after the unplug it survives on the remaining output, which keeps the top bar (`app-integration/multi-output.json`) |
| `V-INTROSPECT-SANDBOX` | After installing the local Flatpak, xdg-desktop-portal-gnome's `Background.GetAppState` omits an unsandboxed client claiming the app ID `org.tuna.VmSandbox`, reports the Flatpak-sandboxed one as running or active, and drops it after it exits |
| `V-SERVICE-BOUNDARY` | On the installed Marlin image, the session user's ordinary app (`tuna-vm-service-boundary`, never the compositor or a portal) is denied `ServiceChannel.OpenWaylandServiceConnection` roles 1-3 and Introspect `GetWindows`, ScreenCast `CreateSession`, Screenshot and Screencast, while two ordinary tagged `OpenWaylandConnection` displays complete a real `wl_display.sync`. It then requests the forged names `org.freedesktop.impl.portal.desktop.gnome`, `org.gnome.Settings.GlobalShortcutsProvider` and `org.gnome.Nautilus`, records each as acquired/queued/already-owned/refused, and re-runs all seven denial controls while holding any name it did get. Refused or already-owned names ran no controls and are reported as such, not as passes. Source-built image only: it does not qualify the published image, wrong-type or bounds cases, disconnect/restart, locked capture or remote-input denial, GlobalShortcuts frontend identity, or document grants (#776 stays open for those); no result generalises to other variants (ADR 0008) |
| `V-SWITCH-MONITOR` | With the 1024x768 second head hotplugged, a real Super+P (QEMU key events, Super held) maps the shell's switch-monitor popup (layer namespace `tuna-monitor-switch` in the compositor's state); P pressed until Mirror is selected (switchMonitor.js `_initialSelection`: the hotplug layout is no switch choice, so it opens on Join Displays) and Super released leaves Mutter `GetCurrentState` with one primary logical monitor at 0,0 showing both heads at the largest mode both offer; Super+P again opens on Join Displays and its release leaves one logical monitor per head at its preferred mode, the primary first at 0,0 and the other beside it; neither choice awaits a Keep Changes confirmation. Evidence: `switch-monitor.json` and `switch-monitor-*.png` |

The artifact (`marlin-vm`) holds `serial.log`, `tuna-lines.log` (every
`tuna-*` line), the boot frames, `V-OVERVIEW.png` (the login overview),
`V-SESSION.png` (the desktop), and `manifest.json`.
The manifest records the base image digest, the test image ID, the Tuna Desktop
package, and the QEMU version. If the run fails or times out (15
minutes), the script prints the relevant serial lines before exiting.

When the shell has printed but has not logged `keybindings:` within
20 seconds, a bounded startup watchdog captures
`shell-startup-stack-1.json` in that boot's artifact directory. It captures
again at 60 seconds if startup is still stalled. If the shell prints
nothing, the first capture is 40 seconds after the DRM output appears.
The CI-only guest layer installs gdb; the dump includes every session
shell thread's kernel wait site/stack and user backtrace, without frame
arguments, locals, or debuginfod downloads. Guest transport/debugger errors
are retained in the JSON instead of hiding the startup failure. This
diagnostic does not restart the shell or relax any readiness gate.

After the assertions pass, `--tour` records a feature tour. The script
sends keys and pointer clicks through QMP to open the overview and search,
the app grid, quick settings, and the calendar. It then opens Disks,
System Monitor, and Files, switches between them with Alt+Tab, and turns
scroll mode on and off (Super+Shift+T, Super+R, Super+Left/Right). Last,
it locks the screen with Super+L and unlocks it with the `tuna-test`
password through PAM. Only the last repeated boot records the tour. The
script takes a screendump twice a second and plays the result back at
double speed. Before each section it inserts a title card, a committed
PNG in `scripts/lib/vm-tour-cards/` (`render.py` there redraws them). The
`tuna-tour` artifact, kept for 30 days, holds `tuna-tour.webm`,
`preview.webp`, and one `T-<section>.png` still per section. The tour
asserts nothing; only a missing video fails the job.

You need `/dev/kvm`, about 30 GB of free disk, and the podman and
`bootc install` commands from the job to run this locally. Do not use your
desktop session for it.

To drive the published image through GDM in a KubeVirt VM with keyboard
and pointer input and save a console frame for every step, see
[Published-image journey through Corral](../corral-journey.md).

To try guest-side code in a running VM before pushing, without the CI
queue or an image rebuild, see [Fast iteration on karnataka](../ci-fast-iteration.md).

## Output hotplug storm

The nested backend has one fixed output, so hotplug runs on real DRM: the
`hotplug` lane of `ci.yml` (4 rounds; `scripts/ci-select-lanes` selects it
for the harness and for the DRM, window, lock, colord, ScreenCast and
DisplayConfig code, and its `H-*` assertions feed the parity ledger), and
the `hotplug` job of the `nested stress` workflow (nightly at 30 rounds, on
`workflow_dispatch`, and on pull requests touching
`scripts/tuna-hotplug-stress` or the workflow). `scripts/tuna-hotplug-stress`
creates a vkms configfs instance (Linux 6.19 or newer; the job pins
`ubuntu-26.04`) with three CRTC/connector pipes. Connector A starts
connected; writing a connector's configfs `status` plugs or unplugs any of
them and makes the kernel send a real udev `HOTPLUG=1` change for the card.
`tuna-compositor --backend drm` runs on that card under a private seatd
and session bus with the GTK shell. Three GTK 4 clients animate every
frame; each is placed on its own output by moving a uinput mouse there,
as Mutter places new windows on the pointer's monitor.

Each round plugs B and C, applies an `ApplyMonitorsConfig` (method 1)
that moves B after C and gives B, or A on odd rounds, its largest
supported scale, toggles the overview with a uinput Super and Escape,
unplugs and replugs the primary every third round, writes a
`monitors.xml` configuration for A+B and replugs B into it every other
round, then unplugs C and B. After every step the compositor state must
show:

- `H-OUTPUTS`: the wl_outputs and DisplayConfig's monitors are exactly the
  connected connectors;
- `H-REHOME`: every window sits on its own output while that is
  connected, else on the primary, and still prefers its own output
  (Mutter's `meta_window_update_for_monitors_changed`);
- `H-CLIENTS`: every client process is alive and keeps drawing frames;
- `H-SCALE` and `H-STORED`: the applied scale and arrangement, and the
  rewritten `monitors.xml`, reach the outputs;
- `H-INPUT`, `H-LIVE`: the overview answers the keyboard, the compositor
  never exits or panics and the shell never exits;
- `H-ALL-UNPLUGGED`: after the rounds, A, B and C in a row at scale 1 are
  all unplugged at once. With no connector the compositor, shell and
  clients stay alive, every window keeps its geometry and its own output
  and the pointer holds (Mutter's `meta_window_update_for_monitors_changed`
  finds no monitor and moves nothing). Plugged back, the arrangement and
  every window's pre-unplug geometry return, the clients draw again and
  the overview and pointer answer;
- `H-COLORD`: the real colord, on a private system bus as in
  `tuna-drm-smoke`'s D-COLORD, lists exactly one display device per
  connected output (`GetDevices`, `Kind` and `XRANDR_name`), and a
  replugged output gets its device id back (Mutter's
  `meta_color_manager_monitors_changed` → `update_devices`).

After the rounds, `H-CAST-REMOVED` plugs B and shares it through the
installed `xdg-desktop-portal-gnome` (the backend's restore data stands in
for the picker) to a `pipewiresrc` consumer on a private PipeWire, then
unplugs B. As Mutter's `meta-stream-monitor.c` `on_monitors_changed`
stops the stream (`meta_stream_stop`, then `on_stream_closed` closes the
session), Mutter's `Session.Closed` and the portal session's `Closed`
must arrive within 5 s, the PipeWire node and the compositor's capture
stream must go, the log must show the stop and no frame attempted for B,
and a new cast of A must stream. Monitor casts survive only a change that
keeps their logical rect (Mutter's `update_monitor`); area casts stay
open and get no frames while no output lies under them. The backend
fetches DisplayConfig's state asynchronously after it starts and on every
`MonitorsChanged` (`displaystatetracker.c`), and a `Start` it handles
before that reply finds no monitor for the restore data and opens the
picker instead. Owning its bus name is not enough, so each cast first waits,
through a session-bus monitor (`scripts/lib/tuna_display_state_watch.py`),
for the backend to have received DisplayConfig's current serial.

`H-GROWTH` bounds the compositor and shell as the churn lane does: final
PSS within round-0 PSS × 1.25 + 64 MiB and fds within round-0 + 32. Each
round's sample in `metrics.jsonl` and `report.json` has, per process, the
kernel's `Pss_Anon`/`Pss_File`/`Pss_Shmem` split, PSS by mapping kind
(heap, anonymous, shared memory, GPU, files), fds and mappings
(`scripts/lib/tuna_process_metrics.py`, shared with `scripts/tuna-stress`);
the gate's line names the processes and kinds that rose most since round
0. `smaps-round0-*` and `smaps-final-*` are each process's mappings after
the first and the last round, `state-round0.json` the compositor state
after the first, and every step in `report.json` has each process's PSS.

After the storm, `H-LOCK-HOTPLUG` locks the session with a uinput
Super+L and plugs B in: the state's `lock_outputs` must list B (the GTK
shell made B its own ext-session-lock surface, as GNOME's unlock dialog
covers every monitor on `monitors-changed`), and every locked frame B
draws (`frame_cost`) must hold no window or layer (`content_roots` 0, no
`drawn_windows`) though client B's window is re-homed onto B. B is
unplugged, then the session unlocks through a real PAM stack (pam_wrapper
serving `tuna-lock` from a private password file, typed on the uinput
keyboard); the clients must draw on A again and Super open the overview.

Pull requests and dispatches run 4 rounds, nightly 30; a dispatch's
`hotplug_rounds` input (and `churn_rounds` for the churn lane) runs
another count, and its `hotplug_heaptrack` input runs the storm a second
time with `--heaptrack`: the compositor and the shell record their
allocation backtraces (`heaptrack/heaptrack-<name>-<pid>.zst`, read with
`heaptrack_print`). That run is a diagnostic, since the profiler's memory
counts in its `H-GROWTH`. The artifacts keep the compositor, shell and
client logs, every step's outputs and window rectangles (`report.json`),
the metrics and the state at a failure.

To run it on a host with Linux 6.19+, colord and sudo, after building
`tuna-compositor` and `tuna-shell-gtk`:

```sh
scripts/tuna-hotplug-stress --rounds 4 --out /tmp/tuna-hotplug-fresh
```

Configuration changes come from connector hotplug the way Mutter's
`meta_monitor_manager_ensure_configured` picks them: a stored
configuration for exactly the connected monitors, else the current or
previous configuration covering them, else a linear one with the primary
kept first. Unlike Mutter, which reads `monitors.xml` once at startup,
the stored configuration is read from the file at each hotplug. Real
panels, EDIDs and multiple GPUs are not covered.

## Shell state across session transitions

`just proof session-sync-proof` runs the real nested runtime with a
supervised `ControlClient` observer and a mapped xdg window. The existing
trusted Rust-only probe injects sleep and seat notifications through the
same internal handlers as logind and libseat; no IPC command or normal
binary flag can inject them. The observer reconnects across pause and
activation and checks that windows, workspaces and overview survive.
Sleep must lock, dismiss overview and redact the window list. A shell
disconnected throughout wake must reconnect into the current locked
state, including when seat activation follows wake.

The GTK CI lane runs this bounded proof and keeps `result.json` and
`runtime.log` in the `session-sync-proof` artifact (built under
`$RUNNER_TEMP`, so the later source-freeze gate sees a clean checkout). This qualifies
runtime/control state propagation on **simulated notifications**, not
physical VT switching, logind suspend delivery or S3. KMS scanout reset,
libseat device-fd revocation and libinput resume still need a native
seat/DRM VM or hardware proof; the nested backend has no such devices.

The stock GNOME Settings journey (`tests/portal-reference/settings-run.sh`)
instead uses a private **dconf** backend. Settings and Tuna's first-run
app-folder initialization are independent writers: keyfile's stale whole-file
rewrite can restore an old `enable-hot-corners` value after the UI has changed
it. The genuine session-bus dconf service merges their writes, with its database
under the fixture's `XDG_CONFIG_HOME`; per-step `*-settings.dconf` snapshots and
fresh independent `gsettings get` reads retain persistence evidence. The
disabled/enabled/cold-restart corner assertions remain unchanged.

The shell-host real-camera lockdown test isolates the **bus daemon's**
HOME/XDG environment as well as the portal child. D-Bus activation otherwise
starts the permission store with the runner's home even though the portal has
a private data directory. Its live permission-store regression calls the
installed service and requires the resulting database inside the fixture.

The main portal fixture also requires bounded child retirement **before**
artifact ownership finalization. On a failed chooser UI step, SIGTERM takes
the chooser owner's normal exit path so its `atexit` hook reaps the independent
GTK input writer. The fixture waits for those direct children and the
compositor's supervised GTK shell, then requires `process-retirement.json`
before traversing artifacts. A missing or failed retirement receipt fails
closed; finalizer inode/type/ownership checks and the primary UI error stay
unchanged. Real-process regressions cover delayed descendant teardown,
abnormal compositor exit, and preserving an existing proof failure.

## One IBus daemon owner

`just proof ibus-owner-proof` (`scripts/tuna-ibus-owner-proof`) runs the
real nested compositor twice and checks that exactly one party owns the
session's `ibus-daemon` (#1014). With no IBus unit, as in every nested
session, the bridge starts one `ibus-daemon --panel disable`: not
daemonized, its own child, in its process group, and the only daemon
for the display, named by the bus file. Before that session ends,
G-IBUS-OWNER-RESTART kills the daemon (the same bridge must start a new
child of its own within 10 s, as systemd's `Restart=on-abnormal` would),
kills the bridge while its daemon runs (nothing of the bridge's group, the
daemon or its config component may be left, and the compositor's
replacement bridge starts its own daemon, whose start the proof slows by
15 s through an `ibus-daemon` shim on `PATH`: the bridge must wait it out,
not give it up), runs `ibus exit` (no daemon may return for 7 s, longer
than the bridge's longest IBus retry) and kills that bridge too (its
replacement starts a daemon again); there are never two daemons. A
daemon's own start-up, up to its bus file and its config component, gets
90 s: what GNOME's session gives its IBus unit (`Type=dbus`, systemd's
`DefaultTimeoutStartSec`), and what the bridge waits for a daemon of its
own. On a loaded host that start-up has taken over 30 s with the new
daemon already the bridge's child. With a unit (`TUNA_IBUS_UNIT`
and a stub `systemctl`) the bridge starts none, asks the manager once
the session is up, and the one daemon is the unit's. After SIGTERM to
the compositor no `ibus-*` process of the display is left: the
compositor retires the bridge's group, and in the unit run the stub
manager stops its unit. It writes `assertions.txt` (`G-IBUS-OWNER-*`),
which the parity-ledger job reads.

## Pointer motion barriers and input aids

Backend motion is coalesced once per output frame, but a raw non-motion
input ends the run **before** accessibility filtering. Mouse Keys consumes
its keypad release without forwarding a key to the window manager; it
must still deliver any pending synthesized motion first. Otherwise a
timer move can arrive a frame after release. Empty barriers do not touch
the delivery clock, and consecutive absolute/relative motion remains
coalesced with relative deltas summed.

The `motion_coalesce::tests` unit tests cover a consumed keypad release
with a pending timer move, all manager non-motion input kinds, empty
barriers, and preservation of motion batching. For the actual nested
backend → accessibility aids → client wire path, run:

```sh
PATH=/usr/bin:$PATH just build -p tuna-compositor -p tuna-shell-gtk
PATH=/usr/bin:$PATH timeout 240 just proof motion-barriers-proof
```

This focused proof needs Xvfb, xdotool, a session bus, and Python GTK4
bindings. It stops the compositor while queueing host motion, a Mouse Keys
press/release, and another motion, so they reach the same backend dispatch.
The real GTK client must see three exact positions and three pointer
frames, with no leaked keypad keys. A second batch of 25 uninterrupted
motions must still produce just its final position and one frame.
`--bin-dir /absolute/path/to/old/target/debug` selects an old build without
altering the assertions: the pre-fix runtime fails because it delivers only
the final position, losing the consumed release's motion boundary.
Processes are resumed, terminated, and reaped on exit; failed proof
artifacts retain `barriers.json`, the compositor state, and the wire log.

## Settings writes in proofs

`scripts/tuna-gtk-shell-proof` keeps GSettings in a private keyfile
(`GSETTINGS_BACKEND=keyfile`). Each writer rewrites the whole file from
the copy it loaded, so two writers at once can lose a key. The
compositor writes `numlock-state` through the `gsettings` CLI after
every Num Lock change. Until its `keyboard.numlock_saving` state field
is `false` again, any setting the proof writes can be undone. Wait for
it after a Num Lock change and before the next `gsettings set`. The
`keyboard.keymap_generation` field goes up each time a keymap is
applied. Wait for it after changing the input sources or `xkb-options`
and before typing.

## Nested stress and torture suite

`nested stress` (`scripts/tuna-stress`, `.github/workflows/stress.yml`)
runs the real compositor and GTK shell nested on Xvfb with a private
session bus, a private system bus of service stubs
(`scripts/lib/tuna-service-stubs.py`), a pam_wrapper unlock stack and the
compositor started at systemd's user-session open-file limit (1024 soft).
Phases, in order (`--phases` runs a subset):

- `churn`: four clients map and destroy 400 windows per round.
- `popup`: four clients each map 60 nested (depth three) popups.
- `protocol`: four live adversaries per mode (`scripts/lib/tuna-wayland-adversary.c`)
  beside a healthy popup client: malformed opcodes, zero and huge buffers,
  out-of-order destruction, invalid and never-acknowledged configures,
  death mid-transaction, 5,000 unthrottled commits each, 300 freshly
  written 2 MiB SHM buffers each, 1,000 connections held open at once, and
  a seeded fuzzer: per attacker 100 sessions of up to 256 random requests
  to every bound global and the objects they create, shaped by each
  request's signature and kept valid in type and lifetime except one
  request in 32 (wrong-typed, destroyed or null objects, edge integers);
  requests that ended earlier sessions are picked less often, and every
  request must be answered within 5 s (the day's seeds are in the report).
- `dbus`: 1,000 notifications, 2,000 `ShowOSD` calls, accelerator grab and
  ungrab floods (then a live grab fires and a departed caller's grab is
  released), 300 tray items registered from their own connections and
  pruned after leaving, and a search-provider query flood with every other
  reply 2.5 s late.
- `scale`: 40 `ApplyMonitorsConfig` scale changes while clients map.
- `services`: NetworkManager, BlueZ and power-profiles stubs vanish (half
  killed) and return ten times; the shell must read each returned daemon
  again without restarting. The IBus bridge's own `ibus-daemon` is killed
  five times under a focused field: typing continues, the bridge starts a
  replacement (never two daemons) and focuses its new input context. After
  `ibus exit` typing goes on without IBus and no daemon returns; a killed
  bridge is restarted by the compositor with its own new daemon, and
  nothing is left in the dead bridge's process group.
- `input`: 1,000 typed keys must arrive exactly once; 2,000 pointer moves;
  a held key's repeat must stop when focus leaves, not resume on refocus
  and not leak into the window that gains focus.
- `swipe`: 60 touchpad swipes interrupted (restarted, Escape mid-gesture,
  cancelled) must settle.
- `lock`: Super+L under an active popup grab, mid-swipe; no key, motion or
  press may reach the client while locked; unlocking with the PAM
  password restores typing.
- `shell`: the shell is SIGKILLed through its restart budget, then once
  more; the recovery overlay's relaunch must bring it back while a client
  survives and keeps input.

Every phase ends by proving the input path (Escape and Super change the
overview). PSS/RSS, fd and mapping counts for the compositor and its
descendants are sampled before and after each phase, per process and with
PSS split by mapping kind (heap, anonymous, shared memory, GPU, files), in
`metrics.jsonl`; a failing growth gate names the phase that grew most and
the process and kind that grew. Final PSS must stay within
warmup × 1.25 + 64 MiB, fds within warmup + 32 and mappings within
warmup × 1.25 + 1024. These diagnostic bounds catch unbounded growth;
they are separate from the GNOME performance targets in #503. A panic,
compositor exit, lost input response, orphaned window or hung worker
fails the lane. Pull requests touching the suite run ten churn rounds;
the nightly run uses 300.

Run it after building the compositor, GTK shell, shell host (IBus bridge)
and wallpaper helper:

```sh
cargo build -p tuna-compositor -p tuna-shell-gtk -p tuna-shell-host -p tuna-wallpaper-svg
scripts/tuna-stress --rounds 10 --out /tmp/tuna-stress-fresh
```

Use a fresh empty artifact directory for each run. Real output hotplug and
the VM endurance soak (`scripts/tuna-vm-soak`, [soak.md](../soak.md)) are
separate lanes.

## Control decoder fuzzing

The `control decoder fuzz` workflow exercises both arbitrary length-prefixed
frames and mutated postcard bodies with a generated valid length prefix.
Successful decodes must re-encode into another valid frame. Seed inputs
include a Hello, a truncated varint, and an oversized declared frame.

Pull requests touching the decoder or fuzz harness run each target for
60 seconds; the nightly lane runs each for 600 seconds. The address
sanitizer, five-second per-input timeout and 2 GiB RSS limit turn crashes,
hangs and runaway allocation into failures. Logs, the resulting corpus,
and crash artifacts are retained for 14 days. A found crash needs a small
regression test in the protocol crate before its fix is merged.

To reproduce locally, install the pinned tool and toolchain, then run:

```sh
rustup toolchain install nightly-2026-11-13
cargo install cargo-fuzz --version 0.13.2 --locked
cargo +nightly-2026-11-13 fuzz run control_body -- -max_total_time=60 -max_len=1048580 -timeout=5 -rss_limit_mb=2048
```

This covers the control decoders of #203; Wayland request handlers are
fuzzed live by the nested stress suite's `protocol` phase.

## When a run fails

Read `nested.log` in the artifacts directory first (`compositor.log` for
`tuna-drm-smoke`); see
[nested session troubleshooting](../nested-session.md#troubleshooting). Do not
retry a deterministic test until it passes: the timing rule in the
[development guide](../development.md#writing-a-test) applies.

If the compositor cannot start the shell at all, for example because
`--shell-bin` or `TUNA_PROOF_BIN_DIR` names a missing binary, `nested.log`
says `shell supervision: SpawnFailed { kind: NotFound }` and has no
`tuna-shell-gtk:` lines. Every gate that waits for the shell then times out,
usually first as A11Y-PANEL. In CI, the `gtk-shell` slices that use
`TUNA_PROOF_BIN_DIR` run only after the `proof-binaries` build step
succeeds.
