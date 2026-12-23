# NVML, nouveau and macOS have no live test

2026-07-27

No CI job runs against real GPU hardware, and hosted runners cannot. The Linux
AMD and Intel backends and parts of the Windows one have live tests that run
wherever they find the hardware and skip elsewhere
(`live_hardware_identity_and_memory` is `#[ignore]`d); a `GPUR_REQUIRE_*`
variable turns a skip into a failure. NVML, nouveau and macOS IOAccelerator have
none. Nothing enforces that any of them runs.

It would take live tests for those three, and a self-hosted runner that sets the
variables, to make a pass a standing guarantee.

Among what rests on reading alone: the 0.11.0 fix for per-process memory under
WDDM was diagnosed from NVIDIA's documentation, and NVIDIA `integrated` comes
from `BusType::Fpci`, never checked on a Jetson (any error gives `false`).
