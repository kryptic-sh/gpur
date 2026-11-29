# 03 Windows AMD sensors

What only AMD's library exposes: power in watts and its limit, hotspot and
memory temperatures, fan percent, and throttle state.

## Library choice (needs a decision)

Both libraries ship with the Adrenalin driver and are present on the development
machine (`amdadlx64.dll` 1.4.0.121, `atiadlxx.dll` 7.25.10.1590):

- **ADLX** (`amdadlx64.dll`) is AMD's supported interface. Its C API is a set of
  vtable interfaces (`IADLXSystem`, then `IADLXPerformanceMonitoringServices`,
  then `IADLXGPUMetrics`), so the FFI is wider. It exposes edge, hotspot and
  memory temperature, GPU and total board power, fan RPM, clocks, voltage and
  VRAM, plus the power-limit tuning services.
- **ADL** (`atiadlxx.dll`, `ADL2_New_QueryPMLogData_Get`) is plain C: one call
  returns an indexed sensor array. The FFI is much smaller, but AMD treats ADL
  as legacy and adds new hardware support to ADLX.

Recommendation: ADLX, because it is the one AMD maintains. If it fails to load,
phase 01's values stand.

## Work

1. Load the DLL at runtime (`LoadLibraryW`, no link-time dependency), so gpur
   still starts on a machine without the AMD driver.
2. Match ADLX GPUs to DXGI adapters by the PCI identity from phase 02 (ADLX
   reports vendor and device ids and a PCI bus number), not by name, because two
   identical cards share a name.
3. Fill `power_w`, `power_limit_w`, `temp_junction_c` (hotspot), `temp_mem_c`
   and `fan_pct`, plus `temp_slowdown_c` and `throttle` where ADLX reports them.
   Prefer ADLX over phase 01 for temperature and clocks only where the live
   check shows ADLX is the more accurate of the two.
4. Hand-written FFI bindings in their own module, with layout assertions
   (`size_of`, `offset_of`) against the SDK headers, and Miri over the decoding.
5. Live test gated on `GPUR_REQUIRE_AMD_WINDOWS`.

Decide before starting: whether hand-written bindings are acceptable, or a
bindings crate is wanted (a new dependency, so the user's call).
