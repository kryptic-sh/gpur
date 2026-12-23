# Gaps in the Intel sensors on Linux

2026-12-01

All low (`src/backend/intel.rs`, `src/backend/intel/host.rs`).

- **No temperature without coretemp** (some VMs): the `x86_pkg_temp` thermal
  zone carries the same reading and is not read.
- **The session peak row drops the `pkg` label** from the package temperature;
  the live readout and `--once` carry it. Labelling it means carrying
  `temp_is_package` into `SessionStats`.
- **The clock is the requested frequency** (`gt_cur_freq_mhz`).
  `gt_act_freq_mhz` is the actual one, and reads 0 while the GT sleeps in RC6.
  Switching was left out of the work that added the sensors.
