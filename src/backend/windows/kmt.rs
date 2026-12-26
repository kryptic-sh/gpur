//! WDDM kernel adapter telemetry through `D3DKMTQueryAdapterInfo`: the
//! temperature, fan, clock and voltage readings Task Manager shows. It is
//! vendor-neutral, so it gets whatever the display driver publishes.

use super::parse::{
    AdapterPerf,
    NodePerf,
};
use windows::Wdk::Graphics::Direct3D::{
    D3DKMT_ADAPTER_PERFDATA,
    D3DKMT_ADAPTER_PERFDATACAPS,
    D3DKMT_CLOSEADAPTER,
    D3DKMT_NODE_PERFDATA,
    D3DKMT_OPENADAPTERFROMDEVICENAME,
    D3DKMT_OPENADAPTERFROMLUID,
    D3DKMT_QUERYADAPTERINFO,
    D3DKMTCloseAdapter,
    D3DKMTOpenAdapterFromDeviceName,
    D3DKMTOpenAdapterFromLuid,
    D3DKMTQueryAdapterInfo,
    KMTQAITYPE_ADAPTERPERFDATA,
    KMTQAITYPE_ADAPTERPERFDATA_CAPS,
    KMTQAITYPE_NODEPERFDATA,
    KMTQUERYADAPTERINFOTYPE,
};
use windows::Win32::Foundation::LUID;
use windows::core::PCWSTR;

/// Ceiling on the engine nodes probed at open. Nodes are numbered densely
/// from 0 and the first refused ordinal ends the count; this only bounds a
/// driver that never refuses one.
const MAX_NODES: u32 = 64;

/// A `D3DKMTQueryAdapterInfo` output struct and the query kind that fills it.
/// Private to this module, which implements it only for the `#[repr(C)]`
/// struct each kind documents; `query` passes `size_of::<Self>()` itself.
trait AdapterInfo {
    const KIND: KMTQUERYADAPTERINFOTYPE;
}

impl AdapterInfo for D3DKMT_ADAPTER_PERFDATA {
    const KIND: KMTQUERYADAPTERINFOTYPE = KMTQAITYPE_ADAPTERPERFDATA;
}

impl AdapterInfo for D3DKMT_ADAPTER_PERFDATACAPS {
    const KIND: KMTQUERYADAPTERINFOTYPE = KMTQAITYPE_ADAPTERPERFDATA_CAPS;
}

impl AdapterInfo for D3DKMT_NODE_PERFDATA {
    const KIND: KMTQUERYADAPTERINFOTYPE = KMTQAITYPE_NODEPERFDATA;
}

/// An open kernel handle to one adapter, closed on drop.
pub struct KmtAdapter {
    handle: u32,
    nodes: u32,
    /// The fan's top speed from the perf caps, read once at open; 0 when the
    /// adapter reports no fan or no caps.
    max_fan_rpm: u32,
}

impl KmtAdapter {
    /// `None` when the kernel refuses the LUID.
    pub fn open(luid: LUID) -> Option<Self> {
        let mut open = D3DKMT_OPENADAPTERFROMLUID {
            AdapterLuid: luid,
            hAdapter: 0,
        };
        if unsafe { D3DKMTOpenAdapterFromLuid(&mut open) }.is_err() {
            return None;
        }
        let mut adapter = KmtAdapter {
            handle: open.hAdapter,
            nodes: 0,
            max_fan_rpm: 0,
        };
        adapter.nodes = (0..MAX_NODES)
            .take_while(|&n| adapter.node(n).is_some())
            .count() as u32;
        adapter.max_fan_rpm = adapter
            .query(D3DKMT_ADAPTER_PERFDATACAPS::default())
            .map_or(0, |caps| caps.MaxFanRPM);
        Some(adapter)
    }

    /// Adapter-wide perf data, `None` when the driver does not support it.
    pub fn adapter_perf(&self) -> Option<AdapterPerf> {
        let raw = self.query(D3DKMT_ADAPTER_PERFDATA::default())?;
        Some(AdapterPerf {
            temperature_dc: raw.Temperature,
            fan_rpm: raw.FanRPM,
            max_fan_rpm: self.max_fan_rpm,
            mem_freq_hz: raw.MemoryFrequency,
        })
    }

    /// Perf data for every engine node found at open that still answers.
    pub fn node_perf(&self) -> Vec<NodePerf> {
        (0..self.nodes).filter_map(|n| self.node(n)).collect()
    }

    fn node(&self, ordinal: u32) -> Option<NodePerf> {
        let raw = self.query(D3DKMT_NODE_PERFDATA {
            NodeOrdinal: ordinal,
            ..Default::default()
        })?;
        Some(NodePerf {
            freq_hz: raw.Frequency,
            max_freq_hz: raw.MaxFrequency,
            voltage_mv: raw.Voltage,
        })
    }

    /// Run `T`'s query with `input` as the in/out buffer. Every struct here
    /// carries a `PhysicalAdapterIndex`, which `Default` leaves at 0, the
    /// first physical adapter.
    fn query<T: AdapterInfo>(&self, mut input: T) -> Option<T> {
        let mut info = D3DKMT_QUERYADAPTERINFO {
            hAdapter: self.handle,
            Type: T::KIND,
            pPrivateDriverData: (&raw mut input).cast(),
            PrivateDriverDataSize: size_of::<T>() as u32,
        };
        unsafe { D3DKMTQueryAdapterInfo(&mut info) }
            .is_ok()
            .then_some(input)
    }
}

impl Drop for KmtAdapter {
    fn drop(&mut self) {
        close(self.handle);
    }
}

/// The LUID of the adapter behind a display adapter device interface, as
/// `CM_Get_Device_Interface_List` names it. `None` when `path` is not
/// NUL-terminated or the kernel does not open it.
pub fn luid_of_interface(path: &[u16]) -> Option<LUID> {
    if path.last() != Some(&0) {
        return None;
    }
    let mut open = D3DKMT_OPENADAPTERFROMDEVICENAME {
        pDeviceName: PCWSTR(path.as_ptr()),
        hAdapter: 0,
        AdapterLuid: LUID::default(),
    };
    if unsafe { D3DKMTOpenAdapterFromDeviceName(&mut open) }.is_err() {
        return None;
    }
    close(open.hAdapter);
    Some(open.AdapterLuid)
}

fn close(handle: u32) {
    let close = D3DKMT_CLOSEADAPTER { hAdapter: handle };
    // A failed close leaves the caller nothing to do.
    let _ = unsafe { D3DKMTCloseAdapter(&close) };
}
