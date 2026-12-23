# Code comments that no longer match the code

2026-10-14

- The module doc of `src/backend/windows.rs` says power and the remaining
  temperatures are not read yet; `windows/adlx.rs` reads them on AMD cards.
- The module doc of `src/backend/amd.rs` says "Windows: ADLX (not yet
  implemented)", and its `probe` has a TODO for the bindings, though
  `windows/adlx.rs` ships them.
- The doc of `parse::retain_unclaimed` says matching an adapter's LUID to a PCI
  address needs SetupAPI or WMI; `windows/pcie.rs::nodes` already resolves the
  LUID to its device node.
- `PID_BASE` in `backend/mock.rs` claims to be above anything the kernel hands
  out, while naming a `pid_max` cap of 2^22 that is above it. Mock pids are
  never signalled whatever their value (`can_signal` is false).
- `ProcRow::gpu_mem_bytes` in `app.rs` links `GpuProcess::gpu_mem_bytes`, which
  is not in scope there, so `cargo doc --no-deps` warns.
