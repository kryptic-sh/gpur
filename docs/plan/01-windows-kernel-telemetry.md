# 01 Windows kernel telemetry

Vendor-neutral sensors from the WDDM kernel interface, the same source Task
Manager's GPU temperature uses. No vendor DLL and no new crate: only the
`Wdk_Graphics_Direct3D` and `Win32_Graphics_DXCore` features of the `windows`
crate the project already depends on.

## Evidence

A throwaway probe on the development machine (RX 7900 XTX + Ryzen iGPU, AMD
driver 32.0.21036.18) opened each adapter by LUID with
`D3DKMTOpenAdapterFromLuid` and called `D3DKMTQueryAdapterInfo`:

- `KMTQAITYPE_ADAPTERPERFDATA` (`D3DKMT_ADAPTER_PERFDATA`): the dGPU returned
  `Temperature=510`, `FanRPM=1066`, `MemoryFrequency=909000000`, `Power=0`; the
  iGPU returned `Temperature=460`, `FanRPM=0`, `MemoryFrequency=3000000000`,
  `Power=81`.
- `KMTQAITYPE_NODEPERFDATA` (`D3DKMT_NODE_PERFDATA`, one query per engine node
  until `STATUS_INVALID_PARAMETER`): `Frequency`, `MaxFrequency` and `Voltage`
  per node (dGPU: 41 MHz idle of 2371 MHz max, at 699 mV).

The units below are inferred from the probe's magnitudes: temperature in tenths
of °C, frequencies in Hz, voltage in mV, and `Power` as tenths of a percent of
the board limit. **Confirm each against Adrenalin's overlay under load before
relying on it**, because the probe ran at idle.

## Work

1. **Telemetry reader**, a new `src/backend/windows/kmt.rs`: open each adapter
   from its DXGI LUID once in `probe`, keep the handle, and close it in `Drop`
   (`D3DKMTCloseAdapter`). On each poll, query the adapter perf data and every
   node's perf data. An unsupported query, or a zero where zero is not a real
   reading, maps to `None`, never to `0`.
   - `temperature_c` = `Temperature / 10`
   - `fan_rpm` = `FanRPM`; `None` when it is 0 on an integrated adapter
   - `mem_clock_mhz` = `MemoryFrequency / 1e6`
   - `clock_mhz` = the highest node `Frequency / 1e6`, so an idle copy engine
     cannot hide a busy 3D one
   - `volt_mv` = the highest node `Voltage`
   - `Power` is a percentage, not watts, so it does not go into `power_w`. Watts
     come from phase 03.
2. **Pure decoding** in `parse.rs` (raw struct to field values), unit-tested
   with the probe's numbers, so CI covers the unit conversions on any host.
3. **Integrated flag**: replace `is_integrated`'s dedicated-versus-shared
   heuristic with DXCore's `IsIntegrated` adapter property, matched to DXGI by
   LUID. Today the Ryzen iGPU's 2 GiB carve-out reports as dedicated memory, so
   it shows `integrated: false`. Keep the heuristic only as a fallback where
   DXCore is missing (Windows 10 before 2004).
4. **Shared memory**: read `\GPU Adapter Memory(*)\Shared Usage` into
   `gtt_used_bytes` and DXGI `SharedSystemMemory` into `gtt_total_bytes`, the
   way the Linux AMD backend reports an APU's GTT pool.
5. **Video engine**: AMD registers its VCN block as `Video Codec` (seen in the
   `GPU Engine` counter set here, beside `Video Decode` and `Video JPEG`). The
   aggregator in `aggregate.rs` matches only `videoencode` and `videodecode`, so
   AMD cards report no media load at all. Map the unified codec engine to
   `video_util_pct`, as `amd.rs` does on Linux.
6. **Live test** beside `live_hardware_identity_and_memory` in `native.rs`,
   skipped by default. With `GPUR_REQUIRE_WINDOWS_TELEMETRY` set, it asserts
   every adapter reports a temperature and a core clock within plausible bounds.

## Unsafe surface

`D3DKMTQueryAdapterInfo` takes a raw pointer and a size. Wrap it once in a
generic helper bounded on `Copy + Default` that passes `size_of::<T>()` itself,
so no call site can pass a mismatched size. Run Miri over the decoding; only the
live test exercises the FFI itself.

## Done when

`gpur --json` on the development machine shows temperature, fan RPM, core and
memory clock, voltage, GTT and video utilization for both adapters, and the iGPU
reports `integrated: true`.
