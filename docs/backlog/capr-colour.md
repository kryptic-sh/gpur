# Take capr's colour detection and lowering

2026-10-08

gpur uses capr for glyphs only. Replace `theme::detect_color_mode` and its own
`rgb_to_256`/`rgb_to_16` with capr's detection and `map_color`, and add a
`--color` / `GPUR_COLOR` / `color` override, which gpur lacks.

capr's auto order differs from gpur's, so the colours drawn may change; give it
a changelog line. Under capr's auto rules a numbered DEC VT `TERM` (`vt100`,
`vt220`) gets no colour, where gpur gives it 16 colours today; say so in the
changelog line. (With `COLORTERM=truecolor` gpur draws truecolour there; capr
still draws none.) capr also takes truecolour from `-direct` and known terminal
names, from `WT_SESSION` even when `TERM` is set, and gives 256 colours to an
unset `TERM`, where gpur gives 16 without `WT_SESSION`.

`rgb_to_16` collapses many of the theme's pastels to one ANSI index; compare
what `nearest_16` does with them.
