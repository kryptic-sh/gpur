# Plan index

Windows sensor parity: give AMD and Intel cards on Windows the stats the Linux
backends show. They come from the generic backend in `src/backend/windows/`: PDH
and DXGI for utilization, memory and processes, and the kernel's adapter perf
data for temperature, fan, clocks and voltage, and the PCI device properties for
the PCIe link. NVIDIA on Windows already goes through NVML and is out of scope.

| Phase                                                   | Status  |
| ------------------------------------------------------- | ------- |
| 01 Windows kernel telemetry                             | done    |
| 02 Windows PCIe link                                    | done    |
| [03 Windows AMD sensors](03-windows-amd-sensors.md)     | planned |
| [04 Windows Intel sensors](04-windows-intel-sensors.md) | planned |

Phases 01 and 02 are vendor-neutral and help every non-NVIDIA card. 03 and 04
fill what only the vendor library knows, and override an earlier phase's value
for the same field only where the vendor figure is better (watts over percent,
hotspot over edge).

## Field coverage

Where each `GpuSnapshot` field comes from, or will, on Windows. "now", 01 and 02
are read today.

| Field                                   | Source on Windows                              |
| --------------------------------------- | ---------------------------------------------- |
| `utilization_pct`, `vram_*`             | PDH (now)                                      |
| `enc_util_pct`, `dec_util_pct`          | PDH (now)                                      |
| `video_util_pct`                        | 01: PDH "Video Codec" engine                   |
| `gtt_used_bytes`, `gtt_total_bytes`     | 01: PDH Shared Usage + DXGI shared (discrete)  |
| `integrated`                            | DXGI memory heuristic (now; see backlog)       |
| `temperature_c`, `fan_rpm`              | 01: D3DKMT adapter perf data                   |
| `clock_mhz`, `mem_clock_mhz`, `volt_mv` | 01: D3DKMT node and adapter perf data          |
| `pcie_gen`, `pcie_width`, `pcie_max_*`  | 02: PnP `DEVPKEY_PciDevice_*`                  |
| `pcie_rx_kbs`, `pcie_tx_kbs`            | no known source; stays `None`                  |
| `temp_junction_c`, `temp_mem_c`         | 03 (AMD), 04 (Intel)                           |
| `power_w`, `power_limit_w`, `fan_pct`   | 03 (AMD), 04 (Intel)                           |
| `temp_slowdown_c`, `throttle`           | 03 (AMD), 04 (Intel), where the library has it |
| `perf_level`, `mem_util_pct`            | 03 (AMD), if ADLX exposes them                 |
