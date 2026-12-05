# wnet

A network traffic monitor for Wayland, meant to stay minimized all the time.
Its window icon shows wmnet's face — a speedometer, lights for received (rx)
and transmitted (tx) packets, and a graph with rx growing from the bottom and
tx from the top — and its window title the interface and both rates as
text, e.g. `wlp3s0: ↓1.2 MB/s ↑40.3 kB/s`.

![wnet in canoe](screenshot.png)

A Rust port of wmnet by Jesse B. Off and Katharine Osborne, from the
[Window Maker dockapps collection](https://repo.or.cz/dockapps.git), built on the
[iconlets](https://github.com/roblillack/iconlets) crate. wmnet draws with plain X11 calls rather than
pixmaps; those are redone pixel for pixel, with its arrow bitmap and the X11
`5x8` font. X11 window icons are replaced by the
[`xdg-toplevel-icon-v1`](https://wayland.app/protocols/xdg-toplevel-icon-v1)
protocol, so the compositor must support it (COSMIC, KWin, …). Without it,
wnet still runs, but only the window title shows the traffic.

Wayland has no initial iconic state, and clients can neither refuse being
restored nor see that they are minimized. wnet asks to be minimized right
after its window is mapped, and again whenever it gets activated (which
restoring it from the dock/taskbar does). The compositor decides whether to
honor that. It also asks to be left out of window switchers, through
`set_skip_switcher` of KDE's `org_kde_plasma_shell` protocol where the
compositor offers it (KWin, canoe). Pass `-w` to make it a normal, visible
window instead.

## Usage

    wnet [-w] [-d display] [-l] [-W device] [-x maxrate] [-i interval]
         [-t txcolor] [-r rxcolor] [-L label] [-F labelfg] [-B labelbg]

* `-B color`, `-F color`: label background (default black) and text
  (default white) colors
* `-d display`: Wayland display socket to use instead of `$WAYLAND_DISPLAY`
* `-i interval`: seconds between updates, 0.1 or more (default 1); the graph
  scrolls by one pixel each time
* `-L label`: show `label` below the graph
* `-l`: use a logarithmic scale, good for fast connections (e.g. with
  `-x 10000000`)
* `-r color`, `-t color`: rx (default red) and tx (default white) colors
* `-W device`: monitor network interface `device`, instead of following
  whichever carries the default route
* `-w`: behave like a normal window (don't minimize on startup, re-minimize
  when restored or skip window switchers)
* `-x maxrate`: bytes per second at the top of the graph (default 120000)

Colors are X11 color names, `#RRGGBB` or `rgb:RR/GG/BB`.

Compared to wmnet, the IP accounting drivers (`-D`, `-T`, `-R`) gave way to
interface counters from `/proc/net/dev`, `-d` (polling delay in
microseconds) became `-i` in seconds, since `-d` names the display, and
`-e`, `-p` and `-u` (run a command on click, promiscuous mode) were dropped.
wmnet sampled ten times a second and averaged; wnet measures once per
interval, so the graph covers 54 intervals. The speedometer also shows up to
999 MB/s before giving up with `XXXX`.

## Platform

Linux only; traffic comes from `/proc/net/dev`, the default route from
`/proc/net/route` and `/proc/net/ipv6_route`.

## Building

    git clone https://github.com/roblillack/wnet
    cd wnet
    cargo build --release

The binary ends up in `target/release/wnet`.

## License

GPL-2.0-or-later, like wmnet. See [COPYING](COPYING).
