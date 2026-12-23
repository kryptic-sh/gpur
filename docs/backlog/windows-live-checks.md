# Windows checks still to make on real machines

2026-08-03

- **Clock and voltage units** of the kernel's perf data (Hz and mV) fit the idle
  readings but were not compared against ADLX or a load.
- **Utilization accuracy** under a controlled GPU load.
- **Board power against Linux's package figure**, on one card: where ADLX has no
  GPU power, `power_w` is board power.
- **Zero handling** rests on one AMD machine; no Intel or NVIDIA driver has been
  checked through `windows/kmt.rs`.
- **Runtime power.** Every poll queries the driver. Whether that keeps a hybrid
  laptop's dGPU out of D3 sleep is untested.
- **The current PCIe link.** Both cards read Gen4 x16 at idle. Whether pci.sys
  refreshes `DEVPKEY_PciDevice_CurrentLinkSpeed` when the link retrains, or only
  at enumeration, was not observed under a load change.
- **Two ADLX instances in one process.** The live tests can make two at once
  (`live_adlx_matches_every_amd_adapter` beside `probe` in
  `live_hardware_identity_and_memory`). Whether `ADLXInitialize`/`ADLXTerminate`
  count references is not in the headers read; if not, one terminate orphans the
  other's objects.
- **The console-control handler** in `main.rs` needs an external control event
  test. The same-console observer checks restoration on a normal `q` exit only.
- **Config and cache paths with no XDG variables**, on Windows and macOS. Every
  test that runs the binary sets `XDG_CONFIG_HOME` / `XDG_CACHE_HOME`, so the
  `~/.config` and `~/.cache` fallback has been read in `hjkl-xdg`, not run
  there.
