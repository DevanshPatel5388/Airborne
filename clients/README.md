# Airborne clients for Windows and Linux

Rust workspace: `core` (shared, OS-neutral), `windows`, `linux`. The macOS
client is the Swift package in `app/` (moving to `clients/macos/`). Layout,
technology choice and first tasks: `MONOREPO.md`.

```
make test-clients       # every Rust test, plus end-to-end runs against the real brain with the fake model
make test-windows       # Windows crate only
make check-windows      # type-check the real Windows backends from any OS (needs the msvc target in rustup)
make test-linux         # Linux crate only
make check-linux        # type-check the Linux backends for x86_64 Linux from any OS (rustup target)
make e2e-linux          # Linux only: real backends against Xvfb, at-spi2-core and GTK windows
make appimage-linux     # Linux x86_64 only: AppImage with the bundled brain (never published)
make build-clients      # release binaries
```

The Windows client's real backends, its fixture app, end-to-end test and MSI
packaging: `windows/README.md`.

Every test runs on any OS: the OS seams (`core/src/backend.rs`: capture,
accessibility, input, process identity) have fakes (`core/src/fakes.rs`) that
never capture the real screen or touch the real pointer or keyboard. The
end-to-end tests start the brain with the scripted fake model
(`scripts/fake_brain.py`, loopback only, no key) when `AIRBORNE_PYTHON` points
at a Python with the brain installed; `make test-clients` sets it.

Try a client against a local brain, with the fakes:

```
cargo run --manifest-path clients/Cargo.toml -p airborne-linux -- --fake --text "show me a dry run"
```

The client verifies that brain by the pairing token it left in your home
folder (see "Owner proof" below). A brain that leaves none, such as an older
one, needs `--use-running-brain`; type `yes` when it asks.

Modes: dry-run (the default), background (needs `--private`: it acts only on
the bound app), guide (explain, point and draw; the client refuses every
acting command itself) and drive (moves the real mouse and keyboard; the
headless binaries refuse it without `--allow-drive`). Drive with `--private`
works on Windows only, where the client refuses every click and key that would
land outside the bound app. Linux cannot confine them, so it refuses the
combination: use background with `--private`, or drive without it.

Password fields: `client.state` reports a focused password field by name with
`secure: true`, never its text. The client itself refuses to type into one
unless the brain marks the command `confirmed: true` (you approved that exact
line): the command fails with `secure_field_unconfirmed`. Text with a Tab or a
line end is checked again after each one, so it can stop partway. A client
that cannot tell what has the focus types as before. By element
(`type #N`) a password field is never typed into, confirmed or not.

## Linux client

```
airborne-linux [--brain URL] [--text TEXT] [--mode dry-run|background|guide|drive] [--private NAME|pid:N]
               [--max-width N] [--yes] [--use-running-brain] [--allow-drive]
```

Screenshots are scaled down by a whole factor to at most 1920 px wide.
`--max-width N` (320 to 7680) sets another cap. A vision model on this
computer (Ollama, LM Studio, vLLM) can take over a minute to read a 1920 px
screenshot on a small GPU or the CPU; `--max-width 1280` sends 960 px on a
1920-wide screen and answers much sooner (public #1225). The brain gives a
model server on this computer up to 300 s per read, and a timeout with one
names this flag.

| Part | X11 | Wayland |
|---|---|---|
| Full screen (default) | root window, RandR monitors | ScreenCast portal, monitor source, PipeWire (`pipewire` feature) |
| Private mode (fail closed) | the target's own window pixmaps (Composite) on a black frame; windows by `_NET_WM_PID` plus /proc start time; a window shows only after Damage reports the app redrew all of it since its pixmap was made (first redirect, map, resize) | ScreenCast portal, window source (the compositor streams that one window) |
| Accessibility (Private mode only) | AT-SPI over zbus, only connections whose pid (and start time) is the target, checked again for every bus name met while walking; password text never read | same |
| Password fields | found through AT-SPI in every app the frame may show (roles, states and rectangles, and the name of the one with the focus; never text) and blacked out; an app that does not answer, or whose coordinates do not match its window, is blacked out whole; without a window to black out, no frame is sent | no frame is sent while one shows |
| Protected windows | windows of bank, payment, wallet and password apps, and system password prompts (polkit agents, keyring, pinentry, askpass), by title, WM_CLASS and program: blacked out, no input into them | not possible, see the limits below |
| Background mode | AT-SPI Action (a press-like action only, never "action 0"), EditableText, Component.GrabFocus; pointer and keyboard untouched; coordinate input refused | same |
| Drive mode (`--allow-drive`, full screen only: refused with `--private`) | XTest (refused while the user holds a modifier) | RemoteDesktop portal |
| Esc twice | XInput2 raw events; XTest input is tagged as the agent's | GlobalShortcuts portal stop shortcut (default Super+Esc), stops everything at once; counts only when the compositor reports the keys it bound |

Background mode needs a working stop monitor: without one (no XInput2, or a
stop shortcut the compositor did not bind) only dry-run and guide run.
Portal calls time out (10 s for a call, 120 s for a dialog answer).
After the Wayland portal opens the stream, Airborne waits up to 5 seconds
for the first usable PipeWire frame. If the portal omits the stream size
or reports an empty size, Airborne uses the frame dimensions.
The capture links only to the portal's own stream: by its `pipewire-serial`
(ScreenCast v6), or, from an older portal, by the node id that session
returned, and only when the portal's PipeWire remote lists that node. If it
does not, capture is refused; it never falls back to another node, such as
a camera.
Frames come as 32-bit RGB in shared memory or, for compositors that share
only DMA-BUFs and require a modifier (niri), as linear DMA-BUFs, which the
CPU reads directly. Tiled DMA-BUF layouts are not offered. If the compositor
and Airborne find no format in common, PipeWire's error ("no more input
formats") stops capture at once instead of after the 5 seconds.

Every real run needs the AT-SPI bus (package `at-spi2-core`) and turns
toolkit accessibility on. Without the bus it does not start, because password
fields could not be found. A frame that cannot be masked is held; after five
in a row the run ends and prints why.

Limits of the masking:

- Wayland does not tell a client which window is in front, where a window is,
  or which app is under the pointer. So a password field cannot be placed in
  the picture (the frame is held instead), and password managers, banks and
  system password prompts are neither blacked out nor protected from input.
  Use `--private` to share one window only.
- Only what an app reports to AT-SPI is found. An app without accessibility
  (some Electron and Java apps, or one started with `NO_AT_BRIDGE=1`) shows
  its password fields. So does a field whose "show password" is on, when the
  app then reports it as plain text.
- A bank or payment page in a browser is recognized by its window title only,
  not by its address. Text in the picture is not read, so card numbers and
  keys on the screen are not found as they are on Windows.

`--private NAME` matches /proc comm, the executable name, X11 WM_CLASS or the
AT-SPI application name; two running instances are refused (use `pid:N`).
The client sends `platform: "linux"` in session.create (the core derives it
from the client name).

What has run where:

- macOS: every pure part (pixels and JPEG, window ownership, paint tracking,
  the AT-SPI walk over a scripted bus, key maps, XInput2 mapping, portal
  parsing, target resolution, the stop-monitor rule) is unit-tested;
  `make check-linux` type-checks and clippy-checks all Linux code except the
  `pipewire` module.
- The masking (`mask.rs`, `protect.rs`) is unit-tested over a scripted bus and
  window list. Its X11, D-Bus and Wayland wiring has not been compiled or run
  on Linux yet: run `make check-linux` and `make e2e-linux`.
- Real Linux (Ubuntu 24.04, Xvfb, throwaway machine): `scripts/e2e.sh`
  passed before the masking was added, and `pw.rs` type-checks against libpipewire. The Wayland portals
  at runtime have not run; the AppImage script has run there (see the PR).
- Wayland Private mode: the portal does not say which process owns the
  window the user picked, so the binding is the user's pick in the dialog.

The AppImage script remaps build paths in the binary (`--remap-path-prefix`),
drops pip's `direct_url.json`, and fails if the home or repo path appears in
the client, the brain or its metadata.

Hosted services (public #1250): the brain the AppImage or the Windows client
starts by itself keeps the shell's keys but runs with `serve
--only-named-hosted`, so the safety check and speech-to-text use a hosted
model only when you named one (`decider` / `stt` in the config file,
`AIRBORNE_DECIDER` / `AIRBORNE_STT`, `--decider` / `--stt`). Both
clients print at the start of every run which hosted services the brain sends
the screen, text or audio to, from its `session.created`; a job an older brain
does not report is printed as "an unknown service". A model server of your own
(Ollama, LM Studio, vLLM) that is not on this computer is named by its host,
from `remote_hosts` in `session.created`; a brain that does not report it gets
"As far as this client can tell, it is this one" instead of a promise that
nothing leaves the computer. `Airborne.AppImage brain`
and `airborne-brain.cmd` run by hand do not add the flag.

Consent before the first frame: a run without `--text` connects, prints
"connected, no screen sent" and exits. It sends no frame, and the client
builds no screen or input backend for it (on Wayland no screen-share dialog).
A real run with `--text` names those hosted services, and the brain itself
when `--brain` is on another machine, then waits for Enter before its first
frame (`--yes` accepts without asking; no terminal and no `--yes` sends no
frame). What is shared and how to stop is printed after the yes. The yes is
kept per recipient in `~/.airborne/client-consent.json`
(`%USERPROFILE%\.airborne` on Windows), and a run that names a service not
accepted yet asks again, as the Mac app's disclosure does. `--fake` runs send
the fixture frame and do not ask.

Owner proof: a launcher that starts the brain (AppRun, `airborne.cmd`, the
Windows client's own start) gives it a fresh 32-byte token in
`AIRBORNE_OWNER_TOKEN`, and the client the same token with
`AIRBORNE_OWNER_BRAIN` naming that brain's URL. The client proves the token
with HMAC-SHA256 over a fresh nonce in `session.create` and stops with "brain
not verified" before any frame unless the brain proves it back in
`session.created` (the Mac app's handshake, `core/src/owner.rs`).

A brain you start by hand writes a pairing token to
`~/.airborne/pair-PORT.token` (`%USERPROFILE%\.airborne` on Windows) and
removes it on exit. For a brain on this computer the client looks for that
file and makes the same proof with it (`core/src/pairing.rs`): the brain
counts as verified and the normal consent rules apply, and a program that
cannot answer is refused with "brain not verified". The file must be a
regular file with exactly 64 hex digits; on Linux and macOS it and its folder
must also belong to you and be closed to everyone else. The token is never
printed.

Any other brain the launch did not start is refused: "brain not verified:
this launch did not start the brain", exit code 4, with no frame and no
request text sent. To use one that left no pairing token, add
`--use-running-brain`. A run with `--text`
then says that Airborne did not start this brain and could not verify it, and
sends no frame, request or app text until you type `yes`. It asks on every
run, `--fake` ones too: an earlier yes and `--yes` do not count, the answer is
not kept, and without a terminal the run is refused. The Windows client starts its brain on the next free
port when another program (not a Airborne brain) holds the asked one.
`AIRBORNE_OWNER_BRAIN` names the brain the token is for, so a token in the
environment is never offered to a brain at another address. Until the proof
matches, the client acts on nothing the brain sends. A brain started with a
token serves only the Airborne that started it, so a second launch while it
runs (a second AppImage, Start menu entry or terminal run) is refused: the
client says another Airborne is running and to close it first, and exits 3.

Dependencies are pinned exactly in `Cargo.toml` and fixed with checksums in
`Cargo.lock`; build with `--locked`. Add one only pinned, with a reason.
Linux: `x11rb` 0.13.2, `zbus` 5.19.2 (pure Rust), `jpeg-encoder` 0.6.1 (pure
Rust, all OSes), `pipewire` 0.9.2 (optional, needs libpipewire-0.3 and clang).
