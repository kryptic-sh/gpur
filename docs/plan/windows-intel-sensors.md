# Windows Intel sensors

Intel Arc and iGPU sensors through the Intel Graphics Control Library (IGCL,
`ControlLib.dll`, installed with the Intel driver). `ctlEnumerateDevices` finds
the cards and `ctlPowerTelemetryGet` returns GPU and VRAM temperature, energy
counters (watts as a delta over the poll interval), frequencies, voltage and fan
speed.

It would fill `temp_junction_c`, `temp_mem_c`, `power_w`, `power_limit_w` and
`fan_pct`, and `temp_slowdown_c` and `throttle` where IGCL has them, and
override a kernel reading of the same field only where the vendor figure is
better (watts over percent, hotspot over edge).

Same shape as `src/backend/windows/adlx.rs`: runtime DLL load, match through the
device node `pcie.rs` resolves (by PnP instance ID or PCI location, whichever
IGCL reports), hand-written bindings with layout assertions, and a live test
gated on `GPUR_REQUIRE_INTEL_WINDOWS`.

**Unverifiable on the development machine**, which has no Intel GPU. Do not
start it without hardware to run the live test on. The
`windows-kernel-telemetry` and `windows-pcie-link` plans already give Intel
cards temperature, clocks and PCIe link wherever the driver reports them.
