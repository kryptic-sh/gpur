//! PCIe link state of each display adapter, from the device properties the
//! PCI bus driver publishes on its device node (`DEVPKEY_PciDevice_*`). The
//! node is found from the adapter's display interface, which the kernel maps
//! to an adapter LUID, so it matches DXGI's adapters exactly.

use super::kmt::luid_of_interface;
use super::parse::{
    multi_sz,
    pcie_gen,
};
use crate::backend::pcie_lanes;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
    CM_Get_DevNode_PropertyW,
    CM_Get_Device_Interface_List_SizeW,
    CM_Get_Device_Interface_ListW,
    CM_Get_Device_Interface_PropertyW,
    CM_LOCATE_DEVNODE_NORMAL,
    CM_Locate_DevNodeW,
    CR_BUFFER_SMALL,
    CR_SUCCESS,
};
use windows::Win32::Devices::Properties::{
    DEVPKEY_Device_InstanceId,
    DEVPROP_TYPE_STRING,
    DEVPROP_TYPE_UINT32,
    DEVPROPTYPE,
};
use windows::Win32::Foundation::{
    DEVPROPKEY,
    LUID,
};
use windows::core::{
    GUID,
    PCWSTR,
};

/// `GUID_DISPLAY_DEVICE_ARRIVAL` (`ntddvdeo.h`): the interface class whose
/// paths `D3DKMTOpenAdapterFromDeviceName` accepts. The older
/// `GUID_DEVINTERFACE_DISPLAY_ADAPTER` names the same devices, but the kernel
/// refuses its paths. Spelled out rather than imported: the `windows` crate has
/// it only in its large display module.
const DISPLAY_ADAPTER: GUID = GUID::from_u128(0x1ca05180_a699_450a_9a0c_de4fbe3ddd89);

/// The `DEVPKEY_PciDevice_*` property set (`pciprop.h`). The `windows` crate
/// has these keys only in its WiFi module. Speeds use the PCIe speed encoding
/// (`DevProp_PciExpressDevice_LinkSpeed_*`: 1 = 2.5 GT/s, 2 = 5 GT/s, …),
/// which is the generation; widths are lanes.
const PCI_DEVICE: GUID = GUID::from_u128(0x3ab22e31_8264_4b4e_9af5_a8d2d8e33e62);
const CURRENT_LINK_SPEED: DEVPROPKEY = DEVPROPKEY {
    fmtid: PCI_DEVICE,
    pid: 9,
};
const CURRENT_LINK_WIDTH: DEVPROPKEY = DEVPROPKEY {
    fmtid: PCI_DEVICE,
    pid: 10,
};
const MAX_LINK_SPEED: DEVPROPKEY = DEVPROPKEY {
    fmtid: PCI_DEVICE,
    pid: 11,
};
const MAX_LINK_WIDTH: DEVPROPKEY = DEVPROPKEY {
    fmtid: PCI_DEVICE,
    pid: 12,
};

/// Attempts at reading the interface list when it grows between sizing the
/// buffer and filling it, which happens only while a device arrives.
const LIST_ATTEMPTS: usize = 3;

/// One adapter's PCI device node.
pub struct PcieNode {
    devinst: u32,
    /// The PnP device instance ID, e.g. `PCI\VEN_1002&DEV_744C&...`.
    instance_id: String,
}

impl PcieNode {
    pub fn instance_id(&self) -> &str {
        &self.instance_id
    }

    /// The negotiated link as (gen, lanes), read fresh: links downtrain at
    /// idle.
    pub fn current(&self) -> (Option<u8>, Option<u32>) {
        self.pair(&CURRENT_LINK_SPEED, &CURRENT_LINK_WIDTH)
    }

    /// The link the device supports at best, as (gen, lanes).
    pub fn max(&self) -> (Option<u8>, Option<u32>) {
        self.pair(&MAX_LINK_SPEED, &MAX_LINK_WIDTH)
    }

    fn pair(&self, speed: &DEVPROPKEY, width: &DEVPROPKEY) -> (Option<u8>, Option<u32>) {
        (
            self.u32_property(speed).and_then(pcie_gen),
            self.u32_property(width).and_then(pcie_lanes),
        )
    }

    fn u32_property(&self, key: &DEVPROPKEY) -> Option<u32> {
        let mut kind = DEVPROPTYPE::default();
        let mut value = 0u32;
        let mut size = size_of::<u32>() as u32;
        let status = unsafe {
            CM_Get_DevNode_PropertyW(
                self.devinst,
                key,
                &mut kind,
                Some((&raw mut value).cast()),
                &mut size,
                0,
            )
        };
        (status == CR_SUCCESS && kind == DEVPROP_TYPE_UINT32 && size == size_of::<u32>() as u32)
            .then_some(value)
    }
}

/// The PCI device node of each display adapter present, with its LUID.
/// Adapters whose node cannot be resolved are left out.
pub fn nodes() -> Vec<(LUID, PcieNode)> {
    interfaces()
        .iter()
        .filter_map(|path| Some((luid_of_interface(path)?, node_of_interface(path)?)))
        .collect()
}

/// Every present display adapter interface path, NUL-terminated.
fn interfaces() -> Vec<Vec<u16>> {
    for _ in 0..LIST_ATTEMPTS {
        let mut len = 0u32;
        let sized = unsafe {
            CM_Get_Device_Interface_List_SizeW(
                &mut len,
                &DISPLAY_ADAPTER,
                PCWSTR::null(),
                CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
            )
        };
        if sized != CR_SUCCESS {
            return Vec::new();
        }
        let mut buf = vec![0u16; len as usize];
        match unsafe {
            CM_Get_Device_Interface_ListW(
                &DISPLAY_ADAPTER,
                PCWSTR::null(),
                &mut buf,
                CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
            )
        } {
            CR_SUCCESS => return multi_sz(&buf),
            CR_BUFFER_SMALL => continue,
            _ => return Vec::new(),
        }
    }
    Vec::new()
}

/// The device node behind an interface path; `None` when the path is not
/// NUL-terminated.
fn node_of_interface(path: &[u16]) -> Option<PcieNode> {
    if path.last() != Some(&0) {
        return None;
    }
    let interface = PCWSTR(path.as_ptr());
    let mut kind = DEVPROPTYPE::default();
    let mut size = 0u32;
    // Sizing call: fails with CR_BUFFER_SMALL and sets `size` in bytes.
    let sized = unsafe {
        CM_Get_Device_Interface_PropertyW(
            interface,
            &DEVPKEY_Device_InstanceId,
            &mut kind,
            None,
            &mut size,
            0,
        )
    };
    if sized != CR_BUFFER_SMALL || kind != DEVPROP_TYPE_STRING {
        return None;
    }
    let mut id = vec![0u16; (size as usize).div_ceil(size_of::<u16>())];
    let mut size = (id.len() * size_of::<u16>()) as u32;
    let read = unsafe {
        CM_Get_Device_Interface_PropertyW(
            interface,
            &DEVPKEY_Device_InstanceId,
            &mut kind,
            Some(id.as_mut_ptr().cast()),
            &mut size,
            0,
        )
    };
    // The string comes back NUL-terminated; refuse one that does not, since
    // `CM_Locate_DevNodeW` reads to the terminator.
    if read != CR_SUCCESS || kind != DEVPROP_TYPE_STRING || id.last() != Some(&0) {
        return None;
    }
    let mut node = 0u32;
    let located =
        unsafe { CM_Locate_DevNodeW(&mut node, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) };
    (located == CR_SUCCESS).then(|| {
        let end = id.iter().position(|&c| c == 0).unwrap_or(id.len());
        PcieNode {
            devinst: node,
            instance_id: String::from_utf16_lossy(&id[..end]),
        }
    })
}
