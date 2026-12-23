# AMD paths no hardware test reaches

2026-08-02

The hardware tests in `amd.rs` were written against an amdgpu APU plus an amdgpu
discrete card. Fixtures alone cover:

- **`radeon`.** No pre-GCN card to run it. The class rule would file one as
  discrete (`is_apu` sees no `gpu_metrics`), which is right but unconfirmed.
- **`pcie_bw`.** The APU marks it unsupported and Navi 31 never implemented it,
  so `pcie_kbs`'s live path needs a Vega or Navi 1x/2x card.
  `pcie_bandwidth_is_reported_only_where_this_asic_counts_it` asserts only the
  absence.
- **Engine utilization and the enc/dec split.** A bare render-node open submits
  no work, so every `drm-engine-*` counter stays absent. Closing it means
  submitting GPU work from a test, which needs a compute runtime, a new
  dependency.
- **Throttling.** No test can make a card hit its cap, so the branch that
  produces a label is never taken on an idle machine.
