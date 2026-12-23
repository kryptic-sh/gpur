# Windows drops adapters by vendor, not by adapter

2026-07-27

`compose_with_generic` (`backend/mod.rs`) tells PDH which PCI vendors the vendor
backends claimed, and `parse::retain_unclaimed` drops all of their adapters. So
an adapter DXGI enumerates that its own vendor's backend does not report is
hidden rather than listed twice, which was chosen as the lesser bug (README,
"Current limitations"). Low.

To match per adapter: `windows/pcie.rs::nodes` already resolves each adapter's
LUID to its device node. Read the node's `DEVPKEY_Device_LocationInfo` or
`DEVPKEY_Device_BusNumber`, match it against NVML's `Device::pci_info().bus_id`
before `retain_unclaimed` runs, and fall back to the vendor filter when either
side declines. No new dependency.

Only `retain_unclaimed` and the composition are unit-tested. That DXGI's
`VendorId` matches the three PCI ids on a real adapter, and that NVML and DXGI
agree on which cards exist, rest on reading.
