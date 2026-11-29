# 02 Windows PCIe link

PCIe generation and width from the PnP device properties, vendor-neutral.

## Evidence

`Get-PnpDeviceProperty` on the development machine returns, for both display
devices: `DEVPKEY_PciDevice_CurrentLinkSpeed` and `MaxLinkSpeed` as the PCIe
generation (`4`), `CurrentLinkWidth` and `MaxLinkWidth` as lanes (`16`), and
`DEVPKEY_Device_LocationInfo` as `PCI bus 3, device 0, function 0`.

## Work

1. **LUID to device node.** Enumerate display adapter interfaces with
   `CM_Get_Device_Interface_List` (`GUID_DEVINTERFACE_DISPLAY_ADAPTER`), open
   each with `D3DKMTOpenAdapterFromDeviceName` to read its LUID, and resolve the
   interface to its device instance (`DEVPKEY_Device_InstanceId`, then
   `CM_Locate_DevNode`).
2. **Read the properties** with `CM_Get_DevNode_PropertyW` into `pcie_gen`,
   `pcie_width`, `pcie_max_gen` and `pcie_max_width`. Read the current values on
   every poll: links downtrain at idle, and showing that is the point.
3. **Side benefit:** the same LUID-to-bus/device/function mapping is what the
   backlog item "Windows vendor exclusion is per vendor, not per adapter" needs
   to match DXGI adapters against NVML devices by PCI BDF. Either do that match
   here or note in the backlog that it is now unblocked.
4. Unit-test the property decoding, and add a live test shaped like
   `live_kernel_telemetry_is_plausible` in `native.rs`.

New `windows` crate features: `Win32_Devices_DeviceAndDriverInstallation` and
`Win32_Devices_Properties`.

PCIe throughput (`pcie_rx_kbs`, `pcie_tx_kbs`) has no known generic Windows
source. It stays `None` unless phase 03 finds it in ADLX.
