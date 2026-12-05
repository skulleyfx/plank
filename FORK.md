# Why this fork exists

This is the PLANK we run in production at a visual effects studio: about 25 Windows
workstations and render nodes, Linux Flame systems, a few Macs, and artists working
from home. Everything here is public. Studio-specific values (addresses, directory
names, keys) live in configuration, never in the code.

## Where it comes from

| Project | What it is | What we use from it |
| --- | --- | --- |
| [PLANK](https://github.com/instinctual/plank) | The original: Linux and Mac hosts, the client, the QUIC transport and the `kymux` FEC library. | The transport, the client, the Linux and Mac hosts as released. |
| [Fernweh](https://github.com/best-day-ever/fernweh) | A source fork of PLANK with its own Windows client, collaboration features and an optional access broker for FreeIPA. | The broker. |
| This fork | A Windows host, Windows client support, Mac and Linux client changes, and an Active Directory broker with an admin page. | Everything below. |

## Why we forked PLANK

**We needed a Windows host.** Most of our workstations run Windows (Nuke, Houdini, Maya)
and PLANK has no Windows host. The Windows sign-in, service, display and capture code
differs enough from Linux that it lives in its own repository,
[plank-host-windows](https://github.com/skulleyfx/plank-host-windows).

**We need one client for every host.** The same Windows or Mac client has to reach our
Windows hosts, the Linux Flames and the Macs. When PLANK 1.1 moved loss recovery to a new
FEC scheme (`plank-native/2`, RFC 6330 repair numbering), older hosts and newer hosts
stopped understanding each other. Our transport and `kymux` branches speak both, so one
client works against PLANK 1.0.x hosts, PLANK 1.1+ Mac hosts and our Windows hosts.

**Studio work needs things a general remote desktop does not.**
- Wacom pens with pressure, tilt, eraser and side buttons, from Windows and Mac clients to
  Windows and Linux hosts, including Flame's Tablet Margins.
- Two workstation displays as one picture, and the Windows login screen when nobody is
  signed in.
- Optional Duo at Windows sign-in, with resume tickets so a reconnect does not ask again.
- Shared screen (watch, then hand over the mouse), and NDI output for review sessions.
- Command as Ctrl on the Mac client, because artists switch between Macs and Windows.

**We ship on our own schedule.** Artists work in this every day, so we keep the versions
that work, own the fixes, and take upstream changes when they work for our mix of hosts.
Generic fixes stay small and separate so they can go back upstream.

## Why we forked the Fernweh broker

Without a broker, every workstation needs its own public address to be reachable from
home. Fernweh's broker solves that: one public address, a sign-in, and a relay port for
the one workstation a person may use. We forked it rather than use it as is because:

- **We run Active Directory, not FreeIPA.** We added a `directory.backend = "ad"` backend.
  Sign-in is the AD password checked with Kerberos (the KDC answer is verified against the
  broker's own keytab). Workstation access comes from AD security groups in one OU
  (`PLANK-<HOST>`, `PLANK-AllHosts`). Lockout follows the domain's own policy, so the
  broker cannot lock an account out faster than AD would, and it never reveals whether
  an account exists.
- **Our second factor is already at the workstation.** The Windows host asks for Duo, so
  the broker does not ask for an OTP as well.
- **We needed an admin view.** A web page ([plank-admin](https://github.com/skulleyfx/plank-admin)) lets admins tick who may reach which workstation (it edits the AD groups) and see who is online. A local status socket shows who is signed in and connected
  where. Optional pictures and hardware labels (for example "RTX 4090 / 128 GB") appear on
  each workstation's tile, along with the PLANK version it runs.
- **Background refreshes do not hold sessions open.** The client's 30-second list refresh
  renews neither the sign-in idle clock nor any relay lease.

Released in host v1.0.103.67 and client v1.0.103.94:
- Hybrid post-quantum key exchange (X25519MLKEM768 through aws-lc-rs, with plain X25519
  as fallback) on the stream transport.
- A client watchdog: a stalled stream shows "Connection lost, reconnecting" and gives up
  after a few minutes instead of sitting on a frozen frame.
- Broker sign-in and workstation tiles in the Windows, Mac and Linux clients, with your own name, logo and
  colours from `client.conf`.

In testing now, not yet released:
- Relay leases that survive a broker restart, so a restart (for example by unattended
  upgrades) no longer freezes every remote session.
- Post-quantum key exchange for the broker's own TLS.

## Repositories and branches

| What | Repository | Branch |
| --- | --- | --- |
| Overview, build scripts, this file | [skulleyfx/plank](https://github.com/skulleyfx/plank) | `windows` |
| Windows host | [skulleyfx/plank-host-windows](https://github.com/skulleyfx/plank-host-windows) | `main` |
| Windows client | [skulleyfx/plank-client](https://github.com/skulleyfx/plank-client) | `windows` |
| Mac and Linux client | [skulleyfx/plank-client](https://github.com/skulleyfx/plank-client) | `mainline` |
| Transport for mixed host versions | [skulleyfx/plank](https://github.com/skulleyfx/plank) | `windows-client-dual-fec` |
| FEC library for mixed host versions | [skulleyfx/plank-kymux](https://github.com/skulleyfx/plank-kymux) | `skulleyfx/dual-fec` |
| Access broker with Active Directory | [skulleyfx/fernweh](https://github.com/skulleyfx/fernweh) | `skulleyfx/broker-admin` |
| Admin web page for the broker | [skulleyfx/plank-admin](https://github.com/skulleyfx/plank-admin) | `main` |

Signed Windows installers: [host](https://github.com/skulleyfx/plank-host-windows/releases) and
[client](https://github.com/skulleyfx/plank-client/releases) releases. The
signatures come from our internal certificate authority, so on a machine outside our
domain Windows shows them as signed by an untrusted publisher.

## Credit

PLANK is by Alan and the instinctual contributors. Fernweh and its broker are by Best Day
Ever. This fork only exists because both are open source. Licenses follow each
component's upstream license.
