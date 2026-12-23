# Intel on Linux: checks that need hardware

2026-08-02

The sensors were checked on one Raptor Lake-P laptop (i915 iGPU beside an NVIDIA
MX550). Not covered:

- **xe throttle.** `gt_throttle` reads `tile0/gt0/freq0/throttle/reason_*` from
  the layout in the kernel's `xe_gt_throttle.c`, pinned by a fixture only. The
  i915 path ran live with every flag 0, so a set flag has only been seen in
  fixtures.
- **RAPL power against a second source.** As root it read 0.01 W idle and about
  0.2 W under glxgears; `perf stat -e power/energy-gpu/` was not installed to
  compare.
- **RAPL across suspend.** Whether the counter resets at all is unverified.
- **The worker-thread test.**
  `the_worker_thread_feeds_the_backend_on_real_hardware` in `intel.rs`: the
  Intel tests ran on the Raptor Lake laptop after it was added, but no result
  for this one is recorded. It runs wherever an Intel card is found;
  `GPUR_REQUIRE_INTEL` makes a machine without one fail.
- **Two vendors on one walk.** `two_cursors_over_one_worker_share_each_walk`
  pins the count, but two live backends have never polled one scanner: on an AMD
  and Intel machine, set `GPUR_REQUIRE_AMD` and `GPUR_REQUIRE_INTEL` and assert
  both backends' process rows land in one poll.
