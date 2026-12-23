# Small fixes in the Windows PDH backend

2026-08-05

Both low, found by reading.

- **Probe failures say nothing.** `windows/native.rs::probe` returns `Option`,
  so a discovery failure cannot reach the user with a reason.
- **Counter names are re-parsed every poll.** `windows/pdh.rs` allocates and
  lowercases each instance name, and the decoding in `parse.rs` then splits and
  formats keys from it again, for every counter. `GPU Engine(*)` alone has
  hundreds of instances on a busy machine. Parsing once per instance would do;
  not profiled.
