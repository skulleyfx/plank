# PLANK on Windows

This branch adds a Windows host and Windows support in the client. It is maintained
by SkulleyFX, on top of instinctual/plank.

| Path | Repository | Branch |
| --- | --- | --- |
| `apps/host/windows` | [skulleyfx/plank-host-windows](https://github.com/skulleyfx/plank-host-windows) | `main` |
| `apps/client` | [skulleyfx/plank-client](https://github.com/skulleyfx/plank-client) | `windows` |
| Mac and Linux client | [skulleyfx/plank-client](https://github.com/skulleyfx/plank-client) | `mainline` (older 1.4.18 Mac patches: `mac`) |
| Access broker (Active Directory) | [skulleyfx/fernweh](https://github.com/skulleyfx/fernweh) | `skulleyfx/broker-admin` |

The other submodules still point at the instinctual repositories. See [FORK.md](FORK.md)
for what this fork changes and why it exists.

The Windows host started from `plank-host-linux`. The Windows sign-in, service and
display code is different enough to live in its own repository. The Windows client
changes are meant to go back to `plank-client` so every platform uses one client.

## Windows host features

- **Service:** runs on the physical console as a Windows service.
- **Sign-in:** a Windows account, followed by an optional DUO push (Auth API).
- **Login screen:** streams the Windows login screen when nobody is signed in.
- **Reconnects:** single-use resume tickets let a reconnect skip a repeat second factor.
- **Resolution:** switches the display it streams to the resolution the client asks
  for, leaving any other display on the workstation alone.
- **Lock on disconnect:** locks the workstation after the last stream ends. The default delay is 30 seconds.
- **Clipboard text:** plain text both ways, 60 KB per copy, `clipboard_text` in `host.conf`.
  Text only is a deliberate choice: files and images are never carried.
- **Two screens:** composites two workstation displays into one picture and arranges
  them side by side for the session, restoring the previous arrangement afterwards.
- **Pen tablets:** forwards Windows pen identity, pressure and tilt. The tablet driver
  must have Windows Ink enabled so the client receives pen events instead of mouse
  events; Windows visual feedback can be disabled separately without disabling Ink.
- **Shared screen:** a second person can watch a host someone is using, view-only by
  default (up to 4 viewers). A viewer can ask for control and the owner allows or denies
  it. Off by default: `shared_screen` in `host.conf`.
- **Windows pen to Windows hosts:** a Wacom pen on a Windows client drives a Windows host
  as a real pen (synthetic pointer API): pressure, tilt, eraser, hover, and side buttons as
  right or middle click. Windows' own pen feedback (the dot, ripples and press-and-hold
  circle) is turned off for the console user while a stream runs and restored afterwards.
- **NDI output:** publishes a workstation screen as an NDI source, for example to feed
  Evercast. It needs the free NDI runtime (NDI Tools) installed on the host and is off by
  default: `ndi_output` in `host.conf`.

Current release: host v1.0.103.67, client v1.0.103.94. Signed MSIs: [host](https://github.com/skulleyfx/plank-host-windows/releases),
[client](https://github.com/skulleyfx/plank-client/releases). The `host.conf` options are
documented in `docs/configuration.md` in
[plank-host-windows](https://github.com/skulleyfx/plank-host-windows).

## Windows client features

- **Wacom pen:** pressure and pen contact come from the Wacom driver (WinTab), so the
  light start and end of a stroke reach the host. WinTab opens a system context only,
  and drives the pen only for a focused PLANK window. `PLANK_WINTAB=0` turns it off.
- **Host pointer while drawing:** on a Linux host, Flame's Tablet Margins stretch the
  pointer, so while the pen is in use the client shows the host's pointer instead of its
  own. A mouse takes the local pointer back once the pen has been quiet for 300 ms.
- **Mac hosts:** connects to Alan's Mac hosts, choosing the display and launch schema
  from the host's version, with text clipboard both ways.
  Client 1.0.103.62 also connects to Mac Host 1.1 and later (which can show the Mac's
  login window): it offers the `plank-native/2` protocol and reads that host's
  RFC 6330 FEC repair numbering. Our own hosts still use `kymux`. The build pins
  plank `windows-client-dual-fec` (kymux `skulleyfx/dual-fec`, 314be69).
- **Pen side buttons:** each side button can be right click, middle click, left click or
  nothing (Settings). A side button held as left click is always released.
- **Pen cursor:** on Windows and Mac hosts the client draws the host's cursor shape at the
  pen's own position, so the cursor never lags behind the pen. Tilt and eraser come from
  WinTab alongside pressure. Tablet PC tap and press-and-hold circles are off over PLANK
  windows.
- **Sound in sync:** audio follows the video clock and drains any playback backlog, so
  sound no longer drifts behind the picture in long sessions.
- **Bitrate:** every encoding profile defaults to 35 Mbps.
- **Two-screen safety:** if a two-screen session never shows a picture (the host
  refuses two screens, or the second window or decoder fails), the client turns two
  screens off for that bookmark, so the next connection uses one screen.
- **Virtual display size:** new bookmarks default to 2560x1440. Existing bookmarks keep
  their saved size.

The client is installed only on the machines that need it. Studio workstations and
render nodes run the host only.

## Capture sources

The Windows client shows only capture sources that the selected host advertises at
runtime.

| Choice | Use | Limits |
| --- | --- | --- |
| `Automatic` | Default. Tries DXGI Desktop Duplication, then WGC. | Uses the first backend that initializes successfully. |
| `DXGI Desktop Duplication` | Lowest latency and multi-monitor/spanned sessions. | Requires a duplicable attached output. |
| `Windows Graphics Capture` | Compatibility fallback for single-output sessions. | Does not support a spanned multi-monitor desktop. |

An explicit choice never silently changes to the other backend. If the requested
backend is unavailable, the connection fails with a clear capture-source error.

## Display layouts

The client asks for a layout and the host either serves it or refuses it.

| Layout | Windows host behaviour |
| --- | --- |
| `physical` | Streams the displays as they are. No mode change, always available. |
| `single` | Switches the streamed display to the requested mode. Other displays are untouched. |
| `dual-horizontal` | Places two workstation displays side by side at the requested modes. |

Virtual displays belonging to other remote-desktop software are ignored when the host
counts its displays: their adapters are matched by name (`Indirect`, `Teradici`,
`Remote`, `DCV`, `Virtual`, `IDD`). The host logs every display with its adapter, its
mode, its position and whether it counted, because a refused layout is otherwise
indistinguishable from a missing display emulator on a machine no shell can reach.

A refused layout no longer fails the connection: the client retries once with the
host's own layout and says so on the stream toolbar. Two screens are not retried,
because one host screen spread across two monitors is not what was asked for.

Two screens need HEVC. H.264 cannot carry a picture wider than 4096 pixels.

## Building

The host is built with MinGW and UCRT64, the client with Visual Studio and Qt 6.10.
Both link the shared Rust QUIC transport, and its ABI must match on both ends;
the current protocol is 13.

The version number is set in two separate places, one per component. Note that nmake
does not notice when the client's version string changes, so the compiled
system-properties object has to be deleted before a version-only rebuild, or the
client reports the previous version and looks like a failed deployment.

## Packaging and signing

WiX 5 builds one MSI per component from `packaging/host/windows` and
`packaging/client/windows`.

`scripts/package/build-windows-msi.ps1` builds the MSIs; it skips a component whose
payload argument is empty. `scripts/package/sign-windows-release.ps1` signs the
programs, builds the MSIs, then signs and timestamps those. Pass `-ClientOnly` or
`-HostOnly` to ship one component without reissuing the other, so no MSI is ever
published carrying a version its binary does not have.

Signing must run in an interactive session of the account holding the certificate:
Windows only unlocks the private key there, so signing over a remote shell fails.

Packaging lessons worth keeping: every `File` element needs a `Name`, or the installed
file is named after the build path; a firewall exception belongs to the component, not
inside a `File`; advertised shortcuts produce a blank icon, so use plain shortcuts with
a real `.ico`; and the host's data directory must survive uninstall, because it holds
the certificate and host ID that keep clients paired.

## Mac and Linux client

Branch `mainline` of plank-client is the PLANK mainline client (1.4.27, macOS and Ubuntu)
with the broker sign-in and workstation tiles described below, plus these changes
(branch `mac` keeps the same changes on 1.4.18):

- **Command as Ctrl:** on Windows and Linux hosts the Command key is sent as Ctrl, so
  Cmd-C, Cmd-V, Cmd-Z and the rest work as Mac users expect. Mac hosts keep Command.
  On by default; a setting turns it off. Command and Control together give one Ctrl.
- **Pen:** the pen cursor is drawn at the local pen for Windows and Mac hosts, and each
  side button can be right, middle or left click or nothing.
- **Crash fix:** focus changes that arrive after a session has finished are ignored.

Packages for Apple Silicon, Intel Macs and Ubuntu 26.04 are in the
[mainline-1.4.27-r2 release](https://github.com/skulleyfx/plank-client/releases/tag/mainline-1.4.27-r2).
The Mac packages are signed with our own identity, not notarized: right-click the .pkg
and choose Open the first time.

## Access broker

Workstations do not need their own public address. The optional broker
(`skulleyfx/broker-admin` in skulleyfx/fernweh) signs people in and hands out a relay
port to the one workstation they asked for. It is the Fernweh broker with an Active
Directory backend added; see [FORK.md](FORK.md) and `docs/fernweh/broker.md` there.

The Windows client (from v1.0.103.94) and the Mac and Linux client (1.4.27-r2) can use it. Add a `[broker]` section to
`client.conf` with the broker's address and certificate pins, and the client shows a
sign-in, then the workstations that person may use as tiles. A remembered sign-in is
tied to the PC's TPM. The name, logo and colours of those screens come from an optional
`[branding]` section (local .png or .svg logos; quote values that contain commas).
Admins manage who may reach which workstation with the
[plank-admin](https://github.com/skulleyfx/plank-admin) web page.

## What is not done yet

- **Post-quantum key exchange for the broker.** The stream transport already uses hybrid
  X25519MLKEM768 (host v1.0.103.67, client v1.0.103.94); the broker's own TLS is in testing.
- **Relay leases that survive a broker restart** are in testing.

## Roadmap

1. Qualify the selectable capture backends across single- and dual-monitor Windows
   workstations, including reconnect, mixed-resolution and display-change tests.
2. Add and qualify a Windows 10-bit 4:4:4 path with accurate color metadata and an
   explicit, capability-driven fallback when the GPU cannot serve the requested mode.
3. Add adaptive WAN behavior for higher round-trip time, constrained bandwidth and
   short packet-loss bursts without increasing local-network latency.
4. Build collaboration sessions that require the desktop user's approval and an
   administrator-policy mode for unattended viewing with an audit trail.
5. Complete the macOS Host path with ScreenCaptureKit capture, hardware HEVC,
   authentication, display lifecycle, packaging and sustained performance tests.
6. Replace the current double PLANK/Windows authentication prompt with the qualified
   single-sign-on design.

Windows pen pressure, tilt and pen identity are implemented. Keep them in the release
regression matrix, including a test that distinguishes real pen events from mouse
fallback.
