# wnet

A network traffic monitor for Wayland which is intended to stay minimized all
the time. Its icon shows a speedometer, lights for received (rx) and
transmitted (tx) packets, and a graph with rx growing from the bottom and tx
from the top; its window title shows the interface and both rates.

![wnet in canoe](screenshot.png)

A Rust port of wmnet by Jesse B. Off and Katharine Osborne, from the
[Window Maker dockapps collection](https://repo.or.cz/dockapps.git). It works
best in [Canoe](https://github.com/roblillack/canoe), but should work with any
compositor that supports
[`xdg-toplevel-icon-v1`](https://wayland.app/protocols/xdg-toplevel-icon-v1)
(COSMIC, KWin, …). Linux only.

## Installation

    cargo install wnet

Then start it from within your Wayland session:

    wnet &

## Usage

    wnet [-w] [-d display] [-l] [-W device] [-x maxrate] [-i interval]
         [-t txcolor] [-r rxcolor] [-L label] [-F labelfg] [-B labelbg]

* `-B color`, `-F color`: label background (default black) and text
  (default white) colors
* `-d display`: Wayland display socket to use instead of `$WAYLAND_DISPLAY`
* `-i interval`: seconds between updates, 0.1 or more (default 1)
* `-L label`: show `label` below the graph
* `-l`: use a logarithmic scale, good for fast connections
* `-r color`, `-t color`: rx (default red) and tx (default white) colors
* `-W device`: monitor network interface `device`, instead of following
  whichever carries the default route
* `-w`: behave like a normal window instead of staying minimized
* `-x maxrate`: bytes per second at the top of the graph (default 120000)

Colors are X11 color names, `#RRGGBB` or `rgb:RR/GG/BB`.

## License

GPL-2.0-or-later, like wmnet.
