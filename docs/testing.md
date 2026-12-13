# Running tests locally

How to run, on your own machine, the checks the `ci` workflow
(`.github/workflows/ci.yml`) runs. For what each
verification layer must prove, see [the test strategy](test-strategy.md).
Install the packages listed under [Prerequisites](development.md#prerequisites)
first; each proof below names anything extra it needs.

Most lanes run on self-hosted runners for this repository's own branches
and on GitHub-hosted runners for forks; the steps and assertions are the
same on both. See [CI runners](ci-runners.md) for what runs where and the
switch back to GitHub-hosted runners.

## Guide map

| Guide | Covers |
|---|---|
| [CI lanes, local checks, and PR checklist](testing/ci-lanes-and-checklist.md) | PR lane selection, merge queue, called workflows, dependency caches, `just` recipes and slices, pre-PR checks, unit-test settings fixtures |
| [Nested, DRM, and VM proofs](testing/nested-and-vm-proofs.md) | Nested proof jobs, native Orca speech proof, Marlin VM lane, output hotplug storm, session transitions, IBus owner, pointer barriers, stress suite, decoder fuzzing, failure triage |
| [Parity, performance, and qualification evidence](testing/parity-and-perf.md) | Parity ledger checks, animation clock and motion policy, frame cost, rounded background blur parity, pixel parity capture, release screenshots, slideshow receipts, installed Core apps |

Detailed design and proof notes for individual areas also live under
`docs/testing/` (listed in [the documentation map](README.md)).

## CI lanes and PR checklist

Full guide: [CI lanes, local checks, and PR checklist](testing/ci-lanes-and-checklist.md).

### Which lanes a pull request runs

See [Which lanes a pull request runs](testing/ci-lanes-and-checklist.md#which-lanes-a-pull-request-runs)
for how `scripts/ci-select-lanes` maps changed paths to proof lanes and round-robin slices.

#### Merge queue

See [Merge queue](testing/ci-lanes-and-checklist.md#merge-queue) for the
`merge_group` fast battery (`gtk-shell-smoke`) and `ci-gate` status rules.

#### Workflows `ci` calls on a pull request

See [Workflows `ci` calls on a pull request](testing/ci-lanes-and-checklist.md#workflows-ci-calls-on-a-pull-request)
for the reusable workflows dispatched by `scripts/ci-select-workflows`.

### Dependency caches

See [Dependency caches](testing/ci-lanes-and-checklist.md#dependency-caches)
for Cargo, tool, GTK, and Arch cache keys and trust boundaries.

### Local iteration with `just`

See [Local iteration with `just`](testing/ci-lanes-and-checklist.md#local-iteration-with-just)
for `just` recipes, build/proof slots, `sccache`, disk cleanup, and focused `--*-only` proof slices.

### Before opening a PR

See [Before opening a PR](testing/ci-lanes-and-checklist.md#before-opening-a-pr)
for `just check`, `scripts/tuna-crate-boundaries`, `TUNA_REQUIRE_PAM_WRAPPER=1`, and crate unit-test suites.

### Settings bindings in unit tests

See [Settings bindings in unit tests](testing/ci-lanes-and-checklist.md#settings-bindings-in-unit-tests)
for `SettingsFixture` in `crates/shell-gtk/src/test_settings.rs`.

## Nested and VM proofs

Full guide: [Nested, DRM, and VM proofs](testing/nested-and-vm-proofs.md).

### Nested proofs

See [Nested proofs](testing/nested-and-vm-proofs.md#nested-proofs)
for `scripts/lib/tuna-proof-session`, the proof jobs table (`journey`, `desktop-proofs`, `gtk-shell`, `drm-smoke`, `hotplug`), and focused gate notes.

### Native Orca speech proof

See [Native Orca speech proof](testing/nested-and-vm-proofs.md#native-orca-speech-proof)
for the `orca-speech` job's Ubuntu Orca build and `G-GREETER-ORCA`.

### Marlin VM lane

See [Marlin VM lane](testing/nested-and-vm-proofs.md#marlin-vm-lane)
for `scripts/tuna-vm-lane`, `V-*` boot and `--app-integration` gates, and the `tuna-tour` artifact.

### Output hotplug storm

See [Output hotplug storm](testing/nested-and-vm-proofs.md#output-hotplug-storm)
for `scripts/tuna-hotplug-stress` (`H-*` gates on vkms configfs).

### Shell state across session transitions

See [Shell state across session transitions](testing/nested-and-vm-proofs.md#shell-state-across-session-transitions)
for `just proof session-sync-proof`, private dconf settings journeys, and process retirement checks.

### One IBus daemon owner

See [One IBus daemon owner](testing/nested-and-vm-proofs.md#one-ibus-daemon-owner)
for `just proof ibus-owner-proof` (`G-IBUS-OWNER-*`).

### Pointer motion barriers and input aids

See [Pointer motion barriers and input aids](testing/nested-and-vm-proofs.md#pointer-motion-barriers-and-input-aids)
for `motion_coalesce::tests` and `just proof motion-barriers-proof`.

### Settings writes in proofs

See [Settings writes in proofs](testing/nested-and-vm-proofs.md#settings-writes-in-proofs)
for `GSETTINGS_BACKEND=keyfile` serialization with `numlock_saving` and `keymap_generation`.

### Nested stress and torture suite

See [Nested stress and torture suite](testing/nested-and-vm-proofs.md#nested-stress-and-torture-suite)
for `scripts/tuna-stress` phases and PSS/fd/mapping growth bounds.

### Control decoder fuzzing

See [Control decoder fuzzing](testing/nested-and-vm-proofs.md#control-decoder-fuzzing)
for `cargo fuzz` reproduction and CI limits.

### When a run fails

See [When a run fails](testing/nested-and-vm-proofs.md#when-a-run-fails)
for `nested.log` / `compositor.log` triage and spawn-failure diagnostics.

## Parity and performance

Full guide: [Parity, performance, and qualification evidence](testing/parity-and-perf.md).

### Parity ledger check

See [Parity ledger check](testing/parity-and-perf.md#parity-ledger-check)
for running `scripts/tuna-ledger check` against local test lists and `assertions.txt` artifacts.

### Animation clock and motion policy

See [Animation clock and motion policy](testing/parity-and-perf.md#animation-clock-and-motion-policy)
for `TUNA_ANIMATION_CLOCK`, `GNOME_SHELL_SLOWDOWN_FACTOR`, and animation/gesture gates.

### Frame cost

See [Frame cost](testing/parity-and-perf.md#frame-cost)
for `frame_cost`, `throttled_windows`, `G-OCCLUSION-CULL`, and `G-CLOCK-DAMAGE`.

### Rounded background blur parity

See [Rounded background blur parity](testing/parity-and-perf.md#rounded-background-blur-parity)
for `scripts/tuna-blur-parity` (`G-BACKGROUND-BLUR-ROUNDED*` and `G-SHELL-BLUR-*`).

### Pixel parity capture (not in CI)

See [Pixel parity capture (not in CI)](testing/parity-and-perf.md#pixel-parity-capture-not-in-ci)
for `scripts/tuna-parity-capture` and `scripts/tuna-gnome-reference`.

### Release screenshots

See [Release screenshots](testing/parity-and-perf.md#release-screenshots)
for the `docs-shots` artifact collector (`scripts/tuna-docs-shots`).

### Slideshow paint identities

See [Slideshow paint identities](testing/parity-and-perf.md#slideshow-paint-identities)
for `scripts/tests/test_stock_slideshow_proof.py`.

### Slideshow receipt identity

See [Slideshow receipt identity](testing/parity-and-perf.md#slideshow-receipt-identity)
for typed `background_paint` receipt schemas and digest validation.

### GNOME Core applications: installed-image evidence

See [GNOME Core applications: installed-image evidence](testing/parity-and-perf.md#gnome-core-applications-installed-image-evidence)
for the partial native Corral receipt for `#397`.
