# 04 Windows Intel sensors

Intel Arc and iGPU sensors through the Intel Graphics Control Library (IGCL,
`ControlLib.dll`, installed with the Intel driver). `ctlEnumerateDevices` finds
the cards and `ctlPowerTelemetryGet` returns GPU and VRAM temperature, energy
counters (watts as a delta over the poll interval), frequencies, voltage and fan
speed.

Same shape as `src/backend/windows/adlx.rs`: runtime DLL load, match through the
device node `pcie.rs` resolves (by PnP instance ID or PCI location, whichever
IGCL reports), hand-written bindings with layout assertions, and a live test
gated on `GPUR_REQUIRE_INTEL_WINDOWS`.

**Unverifiable on the development machine**, which has no Intel GPU. Do not
start it without hardware to run the live test on. Phases 01 and 02 already give
Intel cards temperature, clocks and PCIe link wherever the driver reports them.
