# The Ryzen 7000 iGPU reads as discrete on Windows

2026-11-30

`parse::is_integrated` files it as discrete because DXGI reports its 2 GiB
firmware carve-out as dedicated memory. DXCore's `IsIntegrated` returns false
for it and `KMTQAITYPE_ADAPTERTYPE` marks neither card hybrid, so the DXCore
lookup was written and removed.

What remains is D3D12's `D3D12_FEATURE_DATA_ARCHITECTURE::UMA`, which needs a
D3D12 device per adapter at probe and would wake a sleeping dGPU. The effect is
small: the carve-out shows as VRAM and the shared pool as GTT, as an AMD APU
does on Linux. What differs is the "integrated" label and the pool
`proc_mem_bytes` picks for processes. Low.
