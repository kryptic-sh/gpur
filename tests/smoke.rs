use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

/// A throwaway XDG root for one test. gpur resolves its config/cache/data
/// through hjkl-config, which honours `XDG_*_HOME` on every platform
/// (Windows and macOS included — it deliberately does not use `%APPDATA%`
/// or `~/Library`), so redirecting the three vars is enough to keep the
/// suite off the developer's real `~/.cache/gpur/state.json`.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new(tag: &str) -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "gpur-test-{tag}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Sandbox(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn cmd(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_gpur"));
        cmd.env("XDG_CONFIG_HOME", &self.0);
        cmd.env("XDG_CACHE_HOME", &self.0);
        cmd.env("XDG_DATA_HOME", &self.0);
        // The glyph set is detected from the locale and `TERM`, so a CI
        // runner with `LANG=C` or `TERM=dumb` would turn every `°C` assertion
        // below into an ASCII one. Pin a UTF-8 terminal; the glyph tests
        // override these where they mean to.
        cmd.env("TERM", "xterm-256color");
        cmd.env("LANG", "C.UTF-8");
        cmd.env_remove("LC_ALL");
        cmd.env_remove("LC_CTYPE");
        cmd.env_remove("GPUR_GLYPH_MODE");
        cmd
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn version_prints_name_and_semver() {
    let sb = Sandbox::new("version");
    let out = sb.cmd().arg("--version").output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.starts_with("gpur "), "unexpected --version output: {s}");
}

#[test]
fn help_shows_usage_and_art() {
    let sb = Sandbox::new("help");
    let out = sb.cmd().arg("--help").output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Usage:"), "no usage section: {s}");
    assert!(s.contains("██"), "figlet art missing from help: {s}");
}

#[test]
fn replay_round_trips_a_log_recording() {
    let sb = Sandbox::new("replay");
    let log = sb.path().join("rec.jsonl");

    let rec = sb
        .cmd()
        .args(["--mock", "--once", "--tick-ms", "100", "--log"])
        .arg(&log)
        .output()
        .unwrap();
    assert!(rec.status.success());

    let out = sb
        .cmd()
        .args(["--json", "--tick-ms", "100", "--replay"])
        .arg(&log)
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_str(&String::from_utf8_lossy(&out.stdout)).unwrap();
    assert_eq!(v["backend"], "replay");
    assert_eq!(v["gpus"].as_array().unwrap().len(), 2);
    // Recorded enrichment must survive playback (no re-resolution of pids).
    let procs = v["processes"].as_array().unwrap();
    assert!(
        procs
            .iter()
            .any(|p| p["command"].as_str().unwrap().contains("gpur")),
        "recorded command lost in replay"
    );
}

/// A crafted recording must not smuggle terminal escape sequences through
/// `--once` into the caller's terminal. The TUI strips control characters
/// (ratatui's `set_stringn` filters `char::is_control`); the headless
/// printer mirrors that guarantee — the recording is the untrusted input
/// and `--once` is a raw-printing sink (the audit's end-to-end repro:
/// an OSC 2 window-title sequence inside a GPU name and an OSC 0 sequence
/// inside a command).
#[test]
fn once_strips_control_characters_from_recorded_strings() {
    let sb = Sandbox::new("esci");
    let log = sb.path().join("rec.jsonl");
    std::fs::write(
        &log,
        concat!(
            r#"{"gpus":[{"name":"evil\u001b]2;HACKED\u001b\\ GPU"}],"#,
            r#""processes":[{"pid":1,"gpu_index":0,"command":"run\u001b]0;PWNED\u001b\\me.sh"}]}"#,
            "\n"
        ),
    )
    .unwrap();

    let out = sb
        .cmd()
        .args(["--once", "--tick-ms", "100", "--replay"])
        .arg(&log)
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(
        !out.stdout.contains(&0x1b),
        "escape bytes reached the terminal from a crafted recording: {}",
        String::from_utf8_lossy(&out.stdout)
    );
}

/// A TUI invocation with redirected stdout must fail before it touches
/// anything: `--log` must not create its file, no record may land for a
/// session that never ran, and the failure must be fast (the review finding
/// — `app.poll()` ran before the `is_terminal` guard, so one spurious record
/// was written and the bail was delayed by the first-walk wait).
#[test]
fn redirected_stdout_fails_before_creating_the_log() {
    let sb = Sandbox::new("ttycheck");
    let log = sb.path().join("never.jsonl");
    let out = sb
        .cmd()
        .args(["--mock", "--tick-ms", "100", "--log"])
        .arg(&log)
        .output()
        .unwrap();
    assert!(!out.status.success(), "TUI path accepted redirected stdout");
    assert!(
        !log.exists(),
        "--log file created for a session that never ran"
    );
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("not a terminal"),
        "unexpected error: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A metric the backend could not read is `null` in the record and `n/a` in
/// the plain line — never a 0 that a consumer reads as a real idle sample.
#[test]
fn absent_metrics_are_null_not_zero() {
    let sb = Sandbox::new("nulls");
    let log = sb.path().join("rec.jsonl");
    std::fs::write(
        &log,
        "{\"gpus\":[{\"name\":\"Unreadable GPU\"}],\"processes\":[]}\n",
    )
    .unwrap();

    let out = sb
        .cmd()
        .args(["--json", "--tick-ms", "100", "--replay"])
        .arg(&log)
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_str(&String::from_utf8_lossy(&out.stdout)).unwrap();
    let g = &v["gpus"][0];
    assert_eq!(g["name"], "Unreadable GPU");
    for key in ["utilization_pct", "vram_used_bytes", "vram_total_bytes"] {
        assert!(g[key].is_null(), "{key} should be null, got {}", g[key]);
    }

    let out = sb
        .cmd()
        .args(["--once", "--tick-ms", "100", "--replay"])
        .arg(&log)
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(
        s.contains("util n/a"),
        "plain output fabricated a util: {s}"
    );
    assert!(
        s.contains("mem n/a/n/a"),
        "plain output fabricated a memory pool: {s}"
    );
    assert!(
        !s.contains("shared"),
        "a card that published no memory figure still claimed to know \
         where its bytes live: {s}"
    );
}

/// The process-level counterpart to `absent_metrics_are_null_not_zero`, and
/// the end-to-end check on C4's breaking change.
///
/// The record is written from `ProcRow` and read back into `GpuProcess` —
/// two types serde-compatible only by field-name overlap — so widening one
/// side alone would emit a `null` the reader cannot take: `#[serde(default)]`
/// covers a *missing* key, not an explicit null, and `next_record` skips a
/// record it fails to parse without saying so. That failure mode is silent
/// by construction, which is why this goes through the real binary twice
/// rather than asserting on the shape: replay a hand-written log carrying
/// the nulls, then feed gpur's own emitted record straight back in. If
/// either side of the loop still wanted a number, the second pass would come
/// back with an empty process table (or exit 1 on `no valid JSONL records`)
/// instead of the row.
#[test]
fn absent_process_metrics_survive_a_json_replay_round_trip() {
    let sb = Sandbox::new("procnulls");
    // Above Linux's pid_max, so this pid resolves to nothing here and the
    // sysinfo enrichment cannot quietly fill the host columns back in.
    const PID: u64 = 4_294_967_294;
    let first = sb.path().join("in.jsonl");
    std::fs::write(
        &first,
        format!(
            "{{\"gpus\":[{{\"name\":\"Recorded GPU\",\"utilization_pct\":42.0}}],\
             \"processes\":[{{\"pid\":{PID},\"gpu_index\":0,\"kind\":\"Compute\",\
             \"gpu_util_pct\":null,\"gpu_mem_bytes\":null,\"user\":\"bob\",\
             \"command\":\"train.py\",\"cpu_pct\":null,\"host_mem_bytes\":null}}]}}\n"
        ),
    )
    .unwrap();

    let replay_json = |log: &Path| -> serde_json::Value {
        let out = sb
            .cmd()
            .args(["--json", "--tick-ms", "100", "--replay"])
            .arg(log)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "replay of {} failed: {}",
            log.display(),
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_str(&String::from_utf8_lossy(&out.stdout)).expect("valid JSON")
    };

    let emitted = replay_json(&first);
    let check = |v: &serde_json::Value, pass: &str| {
        let procs = v["processes"].as_array().unwrap();
        assert_eq!(procs.len(), 1, "{pass}: the record's row was dropped: {v}");
        let p = &procs[0];
        assert_eq!(p["pid"].as_u64().unwrap(), PID, "{pass}");
        assert_eq!(p["command"], "train.py", "{pass}");
        for key in ["gpu_util_pct", "gpu_mem_bytes", "cpu_pct", "host_mem_bytes"] {
            assert!(
                p[key].is_null(),
                "{pass}: {key} came back as {} rather than null",
                p[key]
            );
        }
    };
    check(&emitted, "replay of the hand-written log");

    // Close the loop: gpur's own output, fed back to gpur.
    let second = sb.path().join("out.jsonl");
    std::fs::write(&second, format!("{emitted}\n")).unwrap();
    check(&replay_json(&second), "replay of gpur's own record");

    // ...and the plain `--once` row spells both unknowns `-`, the way the
    // per-process utilization column always has.
    let out = sb
        .cmd()
        .args(["--once", "--tick-ms", "100", "--replay"])
        .arg(&first)
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    let line = s
        .lines()
        .find(|l| l.starts_with("  pid "))
        .unwrap_or_else(|| panic!("no process row:\n{s}"));
    let cols: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(cols[4], "-", "plain output fabricated a util: {line:?}");
    assert_eq!(cols[5], "-", "plain output fabricated a gpu-mem: {line:?}");
    assert!(
        !line.contains("MiB"),
        "an unreadable figure still printed a MiB total: {line:?}"
    );
}

#[test]
fn unknown_flag_fails() {
    let sb = Sandbox::new("badflag");
    let out = sb.cmd().arg("--definitely-not-a-flag").output().unwrap();
    assert!(!out.status.success());
}

#[test]
fn json_snapshot_emits_valid_shape() {
    let sb = Sandbox::new("json");
    let out = sb
        .cmd()
        .args(["--mock", "--json", "--tick-ms", "100"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    let v: serde_json::Value = serde_json::from_str(&s).expect("valid JSON");
    assert_eq!(v["backend"], "mock");
    assert_eq!(v["gpus"].as_array().unwrap().len(), 2);
    assert!(v["gpus"][0]["utilization_pct"].is_number());

    // Process rows must be populated and sorted (gpu-mem desc) — this runs
    // on the Windows runner too, where the PTY suite can't.
    let procs = v["processes"].as_array().unwrap();
    assert!(procs.len() >= 4, "expected mock process rows");
    for p in procs {
        assert!(p["pid"].as_u64().unwrap() > 0);
        assert!(p["gpu_index"].is_number());
        assert!(!p["command"].as_str().unwrap().is_empty());
        assert!(!p["user"].as_str().unwrap().is_empty());
        // The mock reports a figure for every row, so these stay numbers
        // even though the field is nullable since C4 — a `null` here would
        // mean the widening had swallowed a value that was actually read.
        assert!(
            p["gpu_mem_bytes"].is_number(),
            "mock gpu-mem came back unread: {p}"
        );
    }
    let first = procs.first().unwrap()["gpu_mem_bytes"].as_u64().unwrap();
    let last = procs.last().unwrap()["gpu_mem_bytes"].as_u64().unwrap();
    assert!(first >= last, "rows not sorted by gpu-mem desc");
    // The snapshot process (this test's child) must attribute itself.
    assert!(
        procs
            .iter()
            .any(|p| p["command"].as_str().unwrap().contains("gpur")),
        "own process missing from attribution"
    );
}

/// Positive control for the two fail-hook tests below: without the hook the
/// mock's single card must render, so `json_exits_nonzero_when_every_poll_fails`
/// cannot pass trivially (the mock's `GPUR_MOCK_FAIL=1` bails on every poll).
#[test]
fn json_snapshot_without_fail_hook_emits_nonempty_gpus() {
    let sb = Sandbox::new("jsonok");
    let out = sb
        .cmd()
        .args(["--mock", "1", "--json", "--tick-ms", "100"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "plain --mock --json failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(
        s.contains("\"Mock GPU 0\""),
        "mock card missing from the JSON snapshot: {s}"
    );
}

/// The headless path must not read a total backend failure as a healthy
/// GPU-less box: when every poll fails, the snapshot is empty only because
/// nothing was ever measured, so exit non-zero with the poll error on stderr
/// instead of printing `{"gpus":[],...}` with exit 0. stdout stays clean for
/// the JSON consumer.
#[test]
fn json_exits_nonzero_when_every_poll_fails() {
    let sb = Sandbox::new("jsonfail");
    let out = sb
        .cmd()
        .args(["--mock", "1", "--json", "--tick-ms", "100"])
        .env("GPUR_MOCK_FAIL", "1")
        .output()
        .unwrap();
    assert!(
        !out.status.success(),
        "all-failed polls printed a snapshot with exit 0"
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("poll failed"),
        "poll error not reported on stderr: {err}"
    );
    assert!(
        err.contains("simulated driver reset"),
        "mock's error not propagated: {err}"
    );
}

/// The plain `--once` counterpart: with every poll failing there is nothing
/// to print, and silence must not read as success to a script either.
#[test]
fn once_exits_nonzero_when_every_poll_fails() {
    let sb = Sandbox::new("oncefail");
    let out = sb
        .cmd()
        .args(["--mock", "1", "--once", "--tick-ms", "100"])
        .env("GPUR_MOCK_FAIL", "1")
        .output()
        .unwrap();
    assert!(!out.status.success(), "all-failed polls exited 0 on --once");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("poll failed"),
        "poll error not reported on stderr: {err}"
    );
    assert!(
        err.contains("simulated driver reset"),
        "mock's error not propagated: {err}"
    );
}

/// The all-polls-failed guard must not be the only one: when the priming
/// poll succeeds and the final poll fails, `gpus` still holds the priming
/// snapshots, and the old guard (empty `gpus` AND an error) let that stale
/// snapshot print with exit 0 — a script keying on the exit code reads a
/// snapshot a tick old as fresh. Any final-poll failure exits non-zero with
/// the error on stderr instead.
#[test]
fn once_exits_nonzero_when_only_the_final_poll_fails() {
    let sb = Sandbox::new("onceprimfail");
    let out = sb
        .cmd()
        .args(["--mock", "1", "--once", "--tick-ms", "100"])
        .env("GPUR_MOCK_FAIL", "2") // tick 1 = priming poll, tick 2 = final
        .output()
        .unwrap();
    assert!(
        !out.status.success(),
        "priming data printed with exit 0: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(
        out.stdout.is_empty(),
        "stale snapshot printed: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("poll failed") && err.contains("simulated driver reset"),
        "final-poll error not reported on stderr: {err}"
    );
}

#[test]
fn completions_flag_covers_all_shells() {
    // A shell-specific dispatch line, not just the binary name: every
    // generator prints "gpur" in its preamble, so a generator emitting only
    // a comment header would pass a bare-name assertion.
    for (shell, marker) in [
        ("bash", "complete -F _gpur"),
        ("zsh", "#compdef gpur"),
        ("fish", "complete -c gpur"),
        (
            "powershell",
            "Register-ArgumentCompleter -Native -CommandName 'gpur'",
        ),
        ("elvish", "set edit:completion:arg-completer[gpur]"),
        ("nushell", "export extern gpur"),
    ] {
        let sb = Sandbox::new(shell);
        let out = sb
            .cmd()
            .args(["--completions", shell])
            .output()
            .expect("spawn gpur");
        assert!(out.status.success(), "--completions {shell} failed");
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            stdout.contains(marker),
            "{shell} completions missing {marker:?}:\n{stdout}"
        );
    }
}

/// Nothing in normal use would notice `--man` rotting — but
/// the packaging CI ships its output as a release asset, which means an empty
/// or truncated render reaches every distro's `man gpur`. The option markers
/// are the assertion with teeth: `.TH` alone would still pass if clap_mangen
/// emitted a header and nothing else, and troff escapes the dashes, so these
/// also catch a renderer that stopped escaping and started emitting raw text.
#[test]
fn man_page_documents_the_current_cli_flags() {
    let sb = Sandbox::new("man");
    let out = sb.cmd().arg("--man").output().expect("spawn gpur");
    assert!(out.status.success(), "--man failed");
    let s = String::from_utf8_lossy(&out.stdout);

    // A roff request first: nothing else may reach stdout ahead of the page.
    assert!(s.starts_with('.'), "not a roff page:\n{s}");
    assert!(s.contains(".TH gpur 1"), "no troff man header:\n{s}");
    assert!(s.contains(".SH OPTIONS"), "no OPTIONS section:\n{s}");
    // Distinctive flags: a man page that no longer tracks `Cli` drops these
    // long before it drops the boilerplate around them.
    for marker in [
        r"\fB\-\-replay\fR",
        r"\fB\-\-graphs\fR",
        r"\fB\-\-tick\-ms\fR",
    ] {
        assert!(s.contains(marker), "man page missing {marker:?}:\n{s}");
    }
}

/// The populated counterpart to `absent_metrics_are_null_not_zero`, which only
/// pins the `n/a` path. `--mock` is deterministic, so the whole plain-text
/// layout can be checked: two cards, three process rows each, every metric
/// filled in. The `16384MiB` total is the load-bearing part — `--once` keeps
/// raw MiB on purpose (a deliberate divergence from the TUI's `human_bytes`,
/// recorded in the backlog's decisions), so a well-meaning switch to `16.0GiB`
/// would silently break every script parsing this output.
#[test]
fn once_prints_populated_plain_rows_for_the_mock_gpus() {
    let sb = Sandbox::new("once");
    let out = sb
        .cmd()
        .args(["--mock", "--once", "--tick-ms", "100"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    let (gpu_lines, proc_lines): (Vec<&str>, Vec<&str>) =
        s.lines().partition(|l| !l.starts_with("  pid "));

    assert_eq!(gpu_lines.len(), 2, "expected one line per mock GPU:\n{s}");
    for (i, line) in gpu_lines.iter().enumerate() {
        assert!(
            line.starts_with(&format!("{i}  Mock GPU {i}  util ")),
            "GPU line {i} malformed: {line:?}"
        );
        // GPU 0 is the mock's unified-memory part: it meters the system
        // pool and says so, where the discrete ones meter their own VRAM and
        // carry the spill pool beside it.
        if i == 0 {
            assert!(
                line.contains("MiB/8192MiB shared"),
                "unified card did not meter its shared pool: {line:?}"
            );
            assert!(
                !line.contains("gtt "),
                "nothing spilled anywhere on a card with one pool: {line:?}"
            );
        } else {
            assert!(
                line.contains("MiB/16384MiB"),
                "memory pool is not raw used/total MiB: {line:?}"
            );
            assert!(
                line.contains("gtt ") && line.contains("MiB/8192MiB"),
                "the spill pool is missing from a discrete card: {line:?}"
            );
        }
        // The mock fills in every optional sensor, so the trailing temp and
        // power segments must both be present and neither may be `n/a`.
        assert!(line.contains("°C"), "temperature dropped: {line:?}");
        assert!(line.ends_with('W'), "power dropped: {line:?}");
        assert!(
            !line.contains("n/a"),
            "mock metric came back unread: {line:?}"
        );
    }

    // Three rows per card, all attributed and all carrying a utilization —
    // `-` here would mean the per-process delta never got its priming poll.
    assert_eq!(
        proc_lines.len(),
        6,
        "expected 3 process rows per card:\n{s}"
    );
    for line in &proc_lines {
        let cols: Vec<&str> = line.split_whitespace().collect();
        assert!(
            cols[1].parse::<u32>().is_ok_and(|pid| pid > 0),
            "process row has no pid: {line:?}"
        );
        assert!(cols[3].parse::<usize>().is_ok(), "no gpu index: {line:?}");
        assert!(
            cols[4].ends_with('%'),
            "per-process utilization missing: {line:?}"
        );
        assert!(cols[5].ends_with("MiB"), "no raw MiB column: {line:?}");
    }
    for command in [
        "ollama runner --model llama3:70b",
        "blender -b scene.blend -f 120",
        "ffmpeg -hwaccel cuda -i in.mkv out.mp4",
    ] {
        assert!(
            s.contains(command),
            "mock command {command:?} missing:\n{s}"
        );
    }
    // Row 0 is gpur itself, deliberately left un-enriched so the host columns
    // come from sysinfo rather than the mock's fabricated table.
    assert!(
        s.contains("gpur"),
        "own process missing from the rows:\n{s}"
    );
}

/// `snapshot` polls twice — a priming poll so delta-based metrics are real,
/// then the one it reports. Only the second may be logged; if the priming poll
/// ever reaches the sink, every `--once --log` invocation silently doubles its
/// record count and poisons the averages of whatever consumes the file.
#[test]
fn once_with_log_writes_exactly_one_record() {
    let sb = Sandbox::new("oncelog");
    let log = sb.path().join("rec.jsonl");

    let out = sb
        .cmd()
        .args(["--mock", "--once", "--tick-ms", "100", "--log"])
        .arg(&log)
        .output()
        .unwrap();
    assert!(out.status.success());

    let body = std::fs::read_to_string(&log).unwrap();
    let records: Vec<&str> = body.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(
        records.len(),
        1,
        "--once --log wrote {} records",
        records.len()
    );
    let v: serde_json::Value = serde_json::from_str(records[0]).expect("valid JSON record");
    assert_eq!(v["gpus"].as_array().unwrap().len(), 2);
}

/// Proves the sandbox is the directory the binary actually reads from: a
/// config planted in it must reach the binary. Without this, a broken
/// redirect would silently fall back to the developer's real dotfiles and
/// every other test in this file would go back to being non-hermetic.
#[test]
fn config_is_read_from_the_sandboxed_xdg_dir() {
    let sb = Sandbox::new("config");
    let dir = sb.path().join("gpur");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("config.toml"), "graphs = \"nope\"\n").unwrap();

    let out = sb.cmd().args(["--mock", "--json"]).output().unwrap();
    assert!(!out.status.success(), "invalid sandbox config was ignored");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("unknown graphs value"),
        "config not loaded from XDG_CONFIG_HOME: {err}"
    );
}

/// `--once` under ASCII glyphs: the degree sign is left out at the source
/// (`71C`), and a recorded non-ASCII name is mapped to ASCII of the same
/// width, so every byte of the output is ASCII. `--json` is data, not display,
/// and keeps the name as recorded.
#[test]
fn once_follows_the_ascii_glyph_mode() {
    let sb = Sandbox::new("once-ascii");
    let out = sb
        .cmd()
        .args([
            "--mock",
            "--once",
            "--tick-ms",
            "100",
            "--glyph-mode",
            "ascii",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8(out.stdout).unwrap();
    assert!(s.is_ascii(), "non-ASCII in ascii --once output:\n{s}");
    for line in s.lines().filter(|l| !l.starts_with("  pid ")) {
        let temp = line
            .split_whitespace()
            .find(|w| w.ends_with('C') && w[..w.len() - 1].parse::<u32>().is_ok());
        assert!(temp.is_some(), "no bare Celsius readout: {line:?}");
    }

    let log = sb.path().join("rec.jsonl");
    std::fs::write(
        &log,
        concat!(
            r#"{"gpus":[{"name":"Rädeon GPU","temperature_c":71.0}],"#,
            r#""processes":[{"pid":1,"gpu_index":0,"command":"rendérér"}]}"#,
            "\n"
        ),
    )
    .unwrap();
    let replay = |args: &[&str]| {
        let out = sb
            .cmd()
            .args(["--tick-ms", "100", "--replay"])
            .arg(&log)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    let ascii = replay(&["--once", "--glyph-mode", "ascii"]);
    assert!(ascii.is_ascii(), "{ascii}");
    assert!(
        ascii.contains("R?deon GPU") && ascii.contains("71C"),
        "{ascii}"
    );
    assert!(ascii.contains("rend?r?r"), "{ascii}");
    let unicode = replay(&["--once", "--glyph-mode", "unicode"]);
    assert!(
        unicode.contains("Rädeon GPU") && unicode.contains("71°C"),
        "{unicode}"
    );
    let widths = |s: &str| s.lines().map(|l| l.chars().count()).collect::<Vec<_>>();
    assert_eq!(
        widths(&ascii),
        widths(&unicode.replace('°', "")),
        "only the degree sign may change a line's length"
    );
    let json = replay(&["--json", "--glyph-mode", "ascii"]);
    assert!(json.contains("Rädeon GPU"), "{json}");
}

/// `GPUR_GLYPH_MODE` beats the config and is beaten by the flag, and auto
/// reads the locale end to end.
#[test]
fn glyph_mode_precedence_reaches_the_binary() {
    let sb = Sandbox::new("glyph-env");
    let dir = sb.path().join("gpur");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("config.toml"), "glyph_mode = \"unicode\"\n").unwrap();
    let once = |env: &[(&str, &str)], args: &[&str]| {
        let mut cmd = sb.cmd();
        cmd.args(["--mock", "--once", "--tick-ms", "100"])
            .args(args);
        for (k, v) in env {
            cmd.env(k, v);
        }
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    assert!(once(&[], &[]).contains("°C"), "config unicode");
    assert!(
        !once(&[("GPUR_GLYPH_MODE", "ascii")], &[]).contains('°'),
        "env over config"
    );
    assert!(
        once(
            &[("GPUR_GLYPH_MODE", "ascii")],
            &["--glyph-mode", "unicode"]
        )
        .contains("°C"),
        "flag over env"
    );
    std::fs::write(dir.join("config.toml"), "glyph_mode = \"auto\"\n").unwrap();
    assert!(once(&[("LANG", "C")], &[]).is_ascii(), "auto under LANG=C");
    assert!(once(&[], &[]).contains("°C"), "auto under C.UTF-8");
}

/// A bad glyph mode is an error naming the expected values, from the
/// environment as from the config — never a silent `auto`.
#[test]
fn a_bad_glyph_mode_is_an_error() {
    let sb = Sandbox::new("glyph-bad");
    let out = sb
        .cmd()
        .env("GPUR_GLYPH_MODE", "fancy")
        .args(["--mock", "--once", "--tick-ms", "100"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("GPUR_GLYPH_MODE") && err.contains("expected auto, unicode or ascii"),
        "{err}"
    );

    let dir = sb.path().join("gpur");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("config.toml"), "glyph_mode = \"nope\"\n").unwrap();
    let out = sb
        .cmd()
        .args(["--mock", "--once", "--tick-ms", "100"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("config glyph_mode") && err.contains("expected auto, unicode or ascii"),
        "{err}"
    );
}
