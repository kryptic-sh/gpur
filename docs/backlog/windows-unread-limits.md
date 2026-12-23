# Power limit and slowdown temperature are not read on Windows

2026-11-30

- **`power_limit_w`** would come from ADLX's GPU tuning services. Their headers
  (`IGPUManualPowerTuning*.h`) were not read, so whether any version reports a
  limit in watts rather than an offset is unchecked.
- **`temp_slowdown_c`** could come from
  `D3DKMT_ADAPTER_PERFDATACAPS::TemperatureMax` (110 on an RX 7900 XTX,
  plausibly whole °C). Which sensor it bounds, edge or hotspot, is unknown.
