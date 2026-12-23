# Readings are unreadable on a light terminal

2026-10-14

`transparent` defaults to `true`, so every user has the built-in theme's
foreground, chosen for its own dark `base`, on whatever the terminal paints. The
README and changelog say so; nothing fixes it.

Measured on Linux (tmux forced to `#ffffff`/`#000000`, WCAG contrast against
white): the primary values in `text` (`#cdd6f4`) are 1.45:1, `yellow`
(`#f9e2af`, "perf P8", "(max …)") 1.27:1 and the green and teal sparkline
legends 1.49:1, while only the dim chrome (`#6c7086`, 4.88:1) stays legible.
Nobody has looked at a real transparent terminal here: the contributor's pull
request screenshots are the only visual check, and the block waveform fallback
is covered by `a_transparent_block_graph_does_not_invert_its_bottom_half`.

Options:

- Leave it documented: a light terminal sets `transparent = false` or a light
  theme.
- Leave the foreground to the terminal too under `transparent`: plain text stays
  legible on any background, but the look changes for existing users and the
  accent colours stay tuned for dark.
- Ask the terminal for its background with an OSC 11 query: nothing to
  configure, but not every terminal answers, so it needs a timeout and one of
  the above as the fallback.
