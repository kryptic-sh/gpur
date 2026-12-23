# Do we want a free-VRAM figure on discrete Arc?

2026-08-02

VRAM use on Arc is a sum over the fdinfo of the processes this user can read, so
it is not the card's own used or free figure. `DRM_I915_QUERY_MEMORY_REGIONS`
and xe's `DRM_XE_DEVICE_QUERY_MEM_REGIONS` publish `probed_size` and
`unallocated_size` per region on `/dev/dri/renderD*` (mode `0666`, so no
privileges). That would give the figure, and the stolen region as its own
instead of folded into the system one. iGPU totals would not change.

It costs a raw ioctl and per-driver structs in a backend that otherwise only
reads sysfs, and opening a device node. Low.

Options: build it, or move this to [declined](../declined.md).
