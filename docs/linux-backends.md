# The Linux backends

What the sysfs and fdinfo readings are worth, where the code does not already
say it. Unchecked paths are in the backlog:
[Intel](backlog/intel-linux-hardware-checks.md),
[AMD](backlog/amd-paths-no-test-reaches.md).

## Intel

- **The system memory total is `MemTotal`**, which is what i915 reports for its
  system region: on a Tiger Lake part,
  `/sys/kernel/debug/dri/*/i915_gem_objects` showed `system: total:0x3d5cc9000`,
  equal to the byte.
- **`temp_slowdown_c` is coretemp's `crit`, which is TjMax.** Where firmware
  sets a TCC offset the package throttles below it, and coretemp does not
  publish the offset.
- **RAPL power needs root**: `energy_uj` is mode 0400. A udev rule granting read
  access would change that per machine; gpur ships none.
- **A RAPL reset can still read as a wrap.** `energy_w` tells them apart by the
  power each implies (`MAX_WRAP_W`), so a reset while the counter sits within
  one poll of that ceiling of the range's top reports one inflated sample.

## Hardware tests

Run green by hand, not by CI: `amd.rs` on an amdgpu APU plus a discrete card
with `GPUR_REQUIRE_AMD`, `GPUR_REQUIRE_AMD_APU` and `GPUR_REQUIRE_AMD_DGPU`, and
`intel.rs` on an Intel machine with `GPUR_REQUIRE_INTEL` (2026-08-02). That
Intel run predates `the_worker_thread_feeds_the_backend_on_real_hardware`, which
has [no recorded result](backlog/intel-linux-hardware-checks.md). The Intel
tests have since run on a Raptor Lake laptop (i915) too; xe has not run on
hardware. The gates are not vacuous: `GPUR_REQUIRE_INTEL` on the AMD machine
fails the Intel tests.
