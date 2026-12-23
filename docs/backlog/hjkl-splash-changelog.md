# hjkl-splash's changelog files a removal against the wrong release

2026-08-03

Belongs in the hjkl repository. Its 0.40.0 entry says the `ratatui` feature and
`start_screen::render` were dropped there, but no published 0.33.x (0.33.3 to
0.33.6) has either, and the crate's `src` is byte-identical between 0.33.6 and
0.40.0. The removal shipped at or before 0.33.3; the whole 0.33 series has no
changelog entries. gpur never called `start_screen::render`, but the next
consumer reading the changelog to judge an upgrade is misled.
