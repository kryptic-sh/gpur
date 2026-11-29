//! WDDM kernel adapter telemetry through `D3DKMTQueryAdapterInfo`: the
//! temperature, fan, clock and voltage readings Task Manager shows. It is
//! vendor-neutral, so it gets whatever the display driver publishes.

use super::parse::{AdapterPerf, NodePerf};
use windows::Wdk::Graphics::Direct3D::{
    D3DKMT_ADAPTER_PERFDATA, D3DKMT_CLOSEADAPTER, D3DKMT_NODE_PERFDATA, D3DKMT_OPENADAPTERFROMLUID,
    D3DKMT_QUERYADAPTERINFO, D3DKMTCloseAdapter, D3DKMTOpenAdapterFromLuid, D3DKMTQueryAdapterInfo,
    KMTQAITYPE_ADAPTERPERFDATA, KMTQAITYPE_NODEPERFDATA, KMTQUERYADAPTERINFOTYPE,
};
use windows::Win32::Foundation::LUID;

/// Ceiling on the engine nodes probed at open. Nodes are numbered densely
/// from 0 and the first refused ordinal ends the count; this only bounds a
/// driver that never refuses one.
const MAX_NODES: u32 = 64;

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::D3DKMT_ADAPTER_PERFDATA {}
    impl Sealed for super::D3DKMT_NODE_PERFDATA {}
}

/// A `D3DKMTQueryAdapterInfo` output struct, tied to the query kind that
/// fills it. Sealed: the kernel writes `size_of::<Self>()` bytes into it, so
/// only the `#[repr(C)]` structs that kind documents may implement it.
trait AdapterInfo: sealed::Sealed + Copy {
    const KIND: KMTQUERYADAPTERINFOTYPE;
}

impl AdapterInfo for D3DKMT_ADAPTER_PERFDATA {
    const KIND: KMTQUERYADAPTERINFOTYPE = KMTQAITYPE_ADAPTERPERFDATA;
}

impl AdapterInfo for D3DKMT_NODE_PERFDATA {
    const KIND: KMTQUERYADAPTERINFOTYPE = KMTQAITYPE_NODEPERFDATA;
}

/// An open kernel handle to one adapter, closed on drop.
pub struct KmtAdapter {
    handle: u32,
    nodes: u32,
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
        };
        adapter.nodes = (0..MAX_NODES)
            .take_while(|&n| adapter.node(n).is_some())
            .count() as u32;
        Some(adapter)
    }

    /// Adapter-wide perf data, `None` when the driver does not support it.
    pub fn adapter_perf(&self) -> Option<AdapterPerf> {
        let raw = self.query(D3DKMT_ADAPTER_PERFDATA {
            PhysicalAdapterIndex: 0,
            ..Default::default()
        })?;
        Some(AdapterPerf {
            temperature_dc: raw.Temperature,
            fan_rpm: raw.FanRPM,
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
            PhysicalAdapterIndex: 0,
            ..Default::default()
        })?;
        Some(NodePerf {
            freq_hz: raw.Frequency,
            voltage_mv: raw.Voltage,
        })
    }

    /// Run `T`'s query with `input` as the in/out buffer. The size passed is
    /// always `T`'s own, and `T::KIND` is the kind that fills a `T`.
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
        let close = D3DKMT_CLOSEADAPTER {
            hAdapter: self.handle,
        };
        // A failed close leaves nothing to do while dropping.
        let _ = unsafe { D3DKMTCloseAdapter(&close) };
    }
}
