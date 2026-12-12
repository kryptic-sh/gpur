use hjkl_config::AppConfig;
use serde::Deserialize;
use std::path::PathBuf;

/// On-disk config. Missing file means these defaults; nothing is ever written.
#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GpurConfig {
    /// Poll interval in milliseconds.
    pub tick_ms: u64,
    /// Path to a theme TOML. None means the built-in theme.
    pub theme: Option<PathBuf>,
    /// Minimum history samples kept per GPU. Not a fixed window: retention
    /// grows with the widest graph drawn (braille packs two samples per
    /// column), so a wide terminal keeps more than this — see `App::poll`.
    pub history_len: usize,
    /// Graph glyph set: "braille" (default), "block", or "ascii".
    pub graphs: String,
    /// Glyph set for the whole frame: "auto" (default), "unicode", or
    /// "ascii". Auto decides from `TERM` and the locale by the rules in
    /// capr's `GlyphMode` docs. ASCII forces the ascii graphs whatever
    /// `graphs` says. `GPUR_GLYPH_MODE` and `--glyph-mode` override it.
    pub glyph_mode: String,
    /// Show the process list under the GPU cards. Default true.
    pub show_processes: bool,
    /// Leave the page background unpainted, so the terminal's own background
    /// (transparency, blur, wallpaper) shows through. Default true; false
    /// paints the theme's background.
    pub transparent: bool,
}

impl Default for GpurConfig {
    fn default() -> Self {
        Self {
            tick_ms: 1000,
            theme: None,
            history_len: 300,
            graphs: "braille".into(),
            glyph_mode: "auto".into(),
            show_processes: true,
            transparent: true,
        }
    }
}

impl AppConfig for GpurConfig {
    const APPLICATION: &'static str = "gpur";
}
