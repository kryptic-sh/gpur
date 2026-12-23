# The Windows backend

Where the generic backend (`src/backend/windows/`) gets each reading, and what
is known about them. NVIDIA on Windows goes through NVML instead. The AMD and
kernel readings were checked on one desktop with an RX 7900 XTX and a Ryzen 7000
iGPU, which says nothing about other drivers or about utilization accuracy under
a controlled load. What is still unchecked is in the
[backlog](backlog/windows-live-checks.md).

## Field sources

| `GpuSnapshot` field                        | Source                                       |
| ------------------------------------------ | -------------------------------------------- |
| `utilization_pct`, `vram_used_bytes`       | PDH                                          |
| `vram_total_bytes`                         | DXGI                                         |
| `enc_util_pct`, `dec_util_pct`             | PDH                                          |
| `video_util_pct`                           | PDH "Video Codec" engine                     |
| `gtt_used_bytes`, `gtt_total_bytes`        | PDH and DXGI shared (discrete)               |
| `integrated`                               | DXGI memory heuristic                        |
| `temperature_c`, `fan_rpm`                 | D3DKMT adapter perf data                     |
| `clock_mhz`, `mem_clock_mhz`, `volt_mv`    | D3DKMT node and adapter perf data            |
| `pcie_gen`, `pcie_width`, `pcie_max_*`     | PnP `DEVPKEY_PciDevice_*`                    |
| `power_w`, `temp_junction_c`, `temp_mem_c` | ADLX (AMD)                                   |
| `pcie_rx_kbs`, `pcie_tx_kbs`               | no known source                              |
| `perf_level`, `mem_util_pct`               | no Windows source found                      |
| `power_limit_w`, `temp_slowdown_c`         | [not read](backlog/windows-unread-limits.md) |
| `fan_pct`, `throttle`                      | not from ADLX                                |

## Known limits

- **The temperature is the edge sensor**, in tenths of °C: it read 46.0 beside
  ADLX's edge 46.0 on the dGPU (47 against 46 on the iGPU).
- **`power_w` means two things**: GPU power where ADLX has it (the iGPU, where
  it moves with CPU load, so socket power, as Linux reports for an APU) and
  total board power where it does not (the RX 7900 XTX). Board power covers more
  of the card than Linux's package figure, so a dGPU can read higher; the two
  have not been compared on one card.
- **ADLX fan speed is not a duty cycle.** Its metrics give RPM and a range,
  which is not what `fan_pct` holds on Linux, and the headers read have no
  throttle or slowdown metric.
- **`D3DKMT_ADAPTER_PERFDATA::Power`** is a percentage of the board limit, not
  watts, and is not read.
- **The Ryzen iGPU reports a Gen4 x16 link** for what is on-die. That is what
  Windows publishes, and it is shown as such.
- **The PDH tests and the decoding run without a GPU**; hosted runners check
  nothing against a real adapter.
- **The native FFI has run under no sanitizer**, and Miri cannot run it.
- **New ADLX slots.** The bindings follow the v2.0 headers and were run against
  a 1.4.0.121 DLL. The `offset_of!` assertions guard a typo, not a header
  change, so re-read the headers before using a new slot.
