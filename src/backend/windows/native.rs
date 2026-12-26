use super::adlx::Adlx;
use super::kmt::KmtAdapter;
use super::parse::{
    is_integrated,
    luid_prefix,
    pid_prefix,
    proc_mem_bytes,
    retain_unclaimed,
    telemetry,
};
use super::pcie::{
    self,
    PcieNode,
};
use super::pdh::{
    collect,
    read_array,
};
use crate::backend::{
    GpuBackend,
    GpuProcess,
    GpuSnapshot,
    ProcKind,
    clamp_pct,
};
use anyhow::{
    Context,
    Result,
};
use std::collections::HashMap;
use std::hash::Hash;
use windows::Win32::Foundation::LUID;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1,
    DXGI_ADAPTER_FLAG_SOFTWARE,
    IDXGIFactory1,
};
use windows::Win32::System::Performance::{
    PDH_HCOUNTER,
    PDH_HQUERY,
    PdhAddEnglishCounterW,
    PdhCloseQuery,
    PdhOpenQueryW,
};
use windows::core::{
    PCWSTR,
    w,
};

const MICROSOFT_BASIC_RENDER: u32 = 0x1414;
const AMD: u32 = 0x1002;

pub fn probe(claimed: &[u16]) -> Option<Box<dyn GpuBackend>> {
    // Filtered once, here, and never again: `poll` maps adapters onto
    // snapshot indices positionally and its contract is that the order is
    // stable across calls, so recomputing the set per poll would shift the
    // device list under the user whenever a vendor backend blinked.
    let mut adapters = retain_unclaimed(enum_adapters(), claimed, |a| a.vendor_id);
    if adapters.is_empty() {
        return None;
    }
    // Opened only for the adapters this backend keeps: a vendor backend's
    // cards would cost a handle and a node probe each for nothing.
    let mut nodes = pcie::nodes();
    // ADLX only where an AMD adapter is left to serve: it costs a library
    // load and an initialization on every other machine for nothing.
    let mut adlx = adapters
        .iter()
        .any(|a| a.vendor_id == AMD)
        .then(Adlx::load)
        .flatten();
    for a in &mut adapters {
        a.kmt = KmtAdapter::open(a.luid);
        if let Some(i) = nodes.iter().position(|(luid, _)| *luid == a.luid) {
            let node = nodes.swap_remove(i).1;
            // A capability, so read once, as the Linux backends cache it.
            a.pcie_max = node.max();
            a.adlx_gpu = adlx.as_ref().and_then(|x| x.gpu(node.instance_id()));
            a.pcie = Some(node);
        }
    }
    // Unloaded again when no adapter matched one of its GPUs.
    if adapters.iter().all(|a| a.adlx_gpu.is_none()) {
        adlx = None;
    }
    let mut query: PDH_HQUERY = Default::default();
    unsafe {
        if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
            return None;
        }
    }
    let add = |path: PCWSTR| -> Option<PDH_HCOUNTER> {
        let mut c: PDH_HCOUNTER = Default::default();
        (unsafe { PdhAddEnglishCounterW(query, path, 0, &mut c) } == 0).then_some(c)
    };
    let util = add(w!(r"\GPU Engine(*)\Utilization Percentage"));
    let dedicated = add(w!(r"\GPU Adapter Memory(*)\Dedicated Usage"));
    let shared = add(w!(r"\GPU Adapter Memory(*)\Shared Usage"));
    let proc_dedicated = add(w!(r"\GPU Process Memory(*)\Dedicated Usage"));
    let proc_shared = add(w!(r"\GPU Process Memory(*)\Shared Usage"));
    if util.is_none() && dedicated.is_none() {
        unsafe { PdhCloseQuery(query) };
        return None;
    }
    // Prime: rate counters need two collections before the first read.
    if collect(query).is_err() {
        unsafe { PdhCloseQuery(query) };
        return None;
    }
    Some(Box::new(PdhBackend {
        query,
        util,
        dedicated,
        shared,
        proc_dedicated,
        proc_shared,
        adapters,
        adlx,
        last_procs: Vec::new(),
    }))
}

struct Adapter {
    /// "luid_0x00000000_0x0000c4cf" — lowercase key matched against
    /// counter instance names.
    luid_key: String,
    name: String,
    /// DXGI's `VendorId` — the PCI vendor id, used once at probe to drop
    /// adapters another backend already claims.
    vendor_id: u32,
    vram_total: u64,
    /// DXGI's `SharedSystemMemory`: on a discrete card, the host RAM it can
    /// spill into, which is what `gtt_*` means elsewhere.
    shared_total: u64,
    integrated: bool,
    luid: LUID,
    /// Kernel telemetry handle, opened in `probe`; `None` when the kernel
    /// refused the LUID.
    kmt: Option<KmtAdapter>,
    /// PCI device node, found in `probe`; `None` when no display interface
    /// resolved to this LUID.
    pcie: Option<PcieNode>,
    /// The node's maximum link as (gen, lanes), read once in `probe`.
    pcie_max: (Option<u8>, Option<u32>),
    /// This adapter's index in `PdhBackend::adlx`, matched in `probe` by PnP
    /// instance ID.
    adlx_gpu: Option<usize>,
}

struct PdhBackend {
    query: PDH_HQUERY,
    util: Option<PDH_HCOUNTER>,
    dedicated: Option<PDH_HCOUNTER>,
    shared: Option<PDH_HCOUNTER>,
    proc_dedicated: Option<PDH_HCOUNTER>,
    proc_shared: Option<PDH_HCOUNTER>,
    adapters: Vec<Adapter>,
    /// AMD's library, where an AMD adapter is listed and the driver ships it.
    adlx: Option<Adlx>,
    /// Built during poll (same PDH collection), served by processes().
    last_procs: Vec<GpuProcess>,
}

impl Drop for PdhBackend {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

impl GpuBackend for PdhBackend {
    fn name(&self) -> &'static str {
        "pdh"
    }

    fn poll(&mut self) -> Result<Vec<GpuSnapshot>> {
        self.last_procs.clear();
        let collected = collect(self.query)?;

        let super::aggregate::Utilization {
            util_by_luid,
            enc_by_luid,
            dec_by_luid,
            video_by_luid,
            util_by_proc,
            proc_graphics,
        } = super::aggregate::aggregate(
            self.util
                .filter(|_| collected)
                .map(read_array)
                .transpose()
                .context("GPU Engine Utilization Percentage")?
                .unwrap_or_default(),
        );

        let dedicated = sum_by(self.dedicated.filter(|_| collected), luid_prefix)
            .context("GPU Adapter Memory Dedicated Usage")?;
        let shared = sum_by(self.shared.filter(|_| collected), luid_prefix)
            .context("GPU Adapter Memory Shared Usage")?;

        // Per-process memory: (pid, luid) -> bytes.
        let proc_key = |inst: &str| Some((pid_prefix(inst)?, luid_prefix(inst)?));
        let proc_ded = sum_by(self.proc_dedicated.filter(|_| collected), proc_key)
            .context("GPU Process Memory Dedicated Usage")?;
        let proc_shr = sum_by(self.proc_shared.filter(|_| collected), proc_key)
            .context("GPU Process Memory Shared Usage")?;

        let luid_to_gpu: HashMap<&str, (usize, bool)> = self
            .adapters
            .iter()
            .enumerate()
            .map(|(i, a)| (a.luid_key.as_str(), (i, a.integrated)))
            .collect();
        let mut procs: HashMap<(u32, String), GpuProcess> = HashMap::new();
        let keys: Vec<(u32, String)> = util_by_proc
            .keys()
            .chain(proc_ded.keys())
            .chain(proc_shr.keys())
            .cloned()
            .collect();
        for key in keys {
            if procs.contains_key(&key) {
                continue;
            }
            let Some(&(gpu_index, integrated)) = luid_to_gpu.get(key.1.as_str()) else {
                continue;
            };
            let mem = proc_mem_bytes(
                integrated,
                proc_ded.get(&key).copied(),
                proc_shr.get(&key).copied(),
            );
            let kind = if proc_graphics.get(&key).copied().unwrap_or(false) {
                ProcKind::Graphics
            } else {
                ProcKind::Compute
            };
            let p = GpuProcess {
                pid: key.0,
                gpu_index,
                kind,
                gpu_util_pct: util_by_proc.get(&key).copied().map(clamp_pct),
                gpu_mem_bytes: mem,
                ..Default::default()
            };
            procs.insert(key, p);
        }
        // No activity filter: every other backend lists any process holding
        // a context, and filtering here made idle rows blink in and out on
        // Windows alone. The sort sinks zero rows to the bottom anyway.
        self.last_procs = procs.into_values().collect();

        Ok(self
            .adapters
            .iter()
            .map(|a| {
                // No counter instance matched this adapter's LUID: PDH
                // published nothing for it, which is not the same as the
                // adapter sitting idle with an empty pool.
                let used = if a.integrated {
                    shared.get(&a.luid_key).copied()
                } else {
                    dedicated.get(&a.luid_key).copied()
                };
                // An integrated adapter's shared pool is already its `vram_*`
                // (see `GpuSnapshot::mem_primary`); only a discrete card has a
                // separate one.
                let (gtt_used, gtt_total) = if a.integrated {
                    (None, None)
                } else {
                    (shared.get(&a.luid_key).copied(), Some(a.shared_total))
                };
                let kernel = a
                    .kmt
                    .as_ref()
                    .map(|k| telemetry(k.adapter_perf(), &k.node_perf()))
                    .unwrap_or_default();
                let (pcie_gen, pcie_width) =
                    a.pcie.as_ref().map(PcieNode::current).unwrap_or_default();
                let vendor = a
                    .adlx_gpu
                    .zip(self.adlx.as_ref())
                    .map(|(i, adlx)| adlx.read(i))
                    .unwrap_or_default();
                GpuSnapshot {
                    name: a.name.clone(),
                    // The adapter LUID is the identity Windows itself
                    // uses to name an adapter across processes.
                    device_id: Some(a.luid_key.clone()),
                    integrated: a.integrated,
                    utilization_pct: util_by_luid.get(&a.luid_key).copied().map(clamp_pct),
                    enc_util_pct: enc_by_luid.get(&a.luid_key).copied().map(clamp_pct),
                    dec_util_pct: dec_by_luid.get(&a.luid_key).copied().map(clamp_pct),
                    video_util_pct: video_by_luid.get(&a.luid_key).copied().map(clamp_pct),
                    vram_used_bytes: used,
                    // DXGI always reports a total for a real adapter.
                    vram_total_bytes: Some(a.vram_total),
                    gtt_used_bytes: gtt_used,
                    gtt_total_bytes: gtt_total,
                    temperature_c: kernel.temperature_c,
                    fan_rpm: kernel.fan_rpm,
                    clock_mhz: kernel.clock_mhz,
                    mem_clock_mhz: kernel.mem_clock_mhz,
                    volt_mv: kernel.volt_mv,
                    // GPU power where the card publishes it (the APU does, as
                    // socket power, like Linux's figure for an APU), total
                    // board power otherwise (the RX 7900 XTX publishes only
                    // that).
                    power_w: vendor.power_w.or(vendor.board_power_w),
                    temp_junction_c: vendor.hotspot_c,
                    temp_mem_c: vendor.memory_c,
                    pcie_gen,
                    pcie_width,
                    pcie_max_gen: a.pcie_max.0,
                    pcie_max_width: a.pcie_max.1,
                    ..Default::default()
                }
            })
            .collect())
    }

    fn processes(&mut self) -> Vec<GpuProcess> {
        self.last_procs.clone()
    }
}

fn enum_adapters() -> Vec<Adapter> {
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for i in 0.. {
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(i) }) else {
            break;
        };
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };
        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0
            || desc.VendorId == MICROSOFT_BASIC_RENDER
        {
            continue;
        }
        let name = String::from_utf16_lossy(&desc.Description)
            .trim_end_matches('\0')
            .to_string();
        let integrated = is_integrated(
            desc.DedicatedVideoMemory as u64,
            desc.SharedSystemMemory as u64,
        );
        out.push(Adapter {
            luid_key: format!(
                "luid_0x{:08x}_0x{:08x}",
                desc.AdapterLuid.HighPart as u32, desc.AdapterLuid.LowPart
            ),
            name,
            vendor_id: desc.VendorId,
            vram_total: if integrated {
                desc.SharedSystemMemory as u64
            } else {
                desc.DedicatedVideoMemory as u64
            },
            shared_total: desc.SharedSystemMemory as u64,
            integrated,
            luid: desc.AdapterLuid,
            kmt: None,
            pcie: None,
            pcie_max: (None, None),
            adlx_gpu: None,
        });
    }
    out
}

/// Sum a wildcard counter's values into buckets keyed off the instance
/// name; instances the key function rejects are skipped.
fn sum_by<K: Eq + Hash>(
    counter: Option<PDH_HCOUNTER>,
    key: impl Fn(&str) -> Option<K>,
) -> Result<HashMap<K, u64>> {
    let mut m = HashMap::new();
    if let Some(c) = counter {
        for (inst, v) in read_array(c)? {
            if let Some(k) = key(&inst) {
                *m.entry(k).or_default() += v as u64;
            }
        }
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Performance::PDH_INVALID_HANDLE;

    #[test]
    fn invalid_counter_is_an_error() {
        let error = read_array(PDH_HCOUNTER::default()).unwrap_err();
        assert!(
            error
                .to_string()
                .contains(&format!("0x{PDH_INVALID_HANDLE:08x}"))
        );
    }

    #[test]
    fn invalid_query_poll_is_an_error() {
        let mut backend = PdhBackend {
            query: PDH_HQUERY::default(),
            util: None,
            dedicated: None,
            shared: None,
            proc_dedicated: None,
            proc_shared: None,
            adapters: Vec::new(),
            adlx: None,
            last_procs: Vec::new(),
        };
        let error = backend.poll().unwrap_err();
        assert!(
            error
                .to_string()
                .contains(&format!("0x{PDH_INVALID_HANDLE:08x}"))
        );
    }

    /// Every reading the kernel publishes on this machine is in a physically
    /// plausible range. Adapters whose driver publishes nothing are skipped,
    /// which on a hosted runner is all of them (DXGI lists only the filtered
    /// Basic Render adapter there). Set `GPUR_REQUIRE_WINDOWS_TELEMETRY=1` on a
    /// machine whose driver is known to publish perf data, and an adapter
    /// reporting no temperature or no core clock becomes a failure.
    #[test]
    fn live_kernel_telemetry_is_plausible() {
        let required = std::env::var_os("GPUR_REQUIRE_WINDOWS_TELEMETRY").is_some();
        let mut checked = 0;
        for a in enum_adapters() {
            let Some(k) = KmtAdapter::open(a.luid) else {
                assert!(!required, "{}: the kernel refused its LUID", a.name);
                continue;
            };
            let t = telemetry(k.adapter_perf(), &k.node_perf());
            if required {
                assert!(t.temperature_c.is_some(), "{}: no temperature", a.name);
                assert!(t.clock_mhz.is_some(), "{}: no core clock", a.name);
            }
            if let Some(temp) = t.temperature_c {
                assert!((1.0..=125.0).contains(&temp), "{}: {temp} °C", a.name);
            }
            // 0 is a clock-gated engine, which an idle card reports often.
            if let Some(clock) = t.clock_mhz {
                assert!(clock <= 5000, "{}: {clock} MHz", a.name);
            }
            // A clock-gated RX 7900 XTX reads as low as 55 mV, so only the
            // ceiling bounds it; zero already decodes as unknown.
            if let Some(mv) = t.volt_mv {
                assert!(mv <= 2000, "{}: {mv} mV", a.name);
            }
            if let Some(rpm) = t.fan_rpm {
                assert!(rpm <= 10_000, "{}: {rpm} RPM", a.name);
            }
            checked += 1;
        }
        assert!(!required || checked > 0, "no adapter to check");
    }

    /// Every adapter's PCIe link resolves through its display interface and
    /// runs within its own maximum. On a hosted runner DXGI lists only the
    /// filtered Basic Render adapter, so only `pcie::nodes` runs and nothing is
    /// compared. Under `GPUR_REQUIRE_WINDOWS_TELEMETRY` every adapter must
    /// resolve to a node, and every discrete one must report a full link; an
    /// integrated adapter may have no PCIe link to report.
    #[test]
    fn live_pcie_link_is_within_its_maximum() {
        let required = std::env::var_os("GPUR_REQUIRE_WINDOWS_TELEMETRY").is_some();
        let nodes = pcie::nodes();
        let mut checked = 0;
        for a in enum_adapters() {
            let Some((_, node)) = nodes.iter().find(|(luid, _)| *luid == a.luid) else {
                assert!(!required, "{}: no PCI device node", a.name);
                continue;
            };
            checked += 1;
            let ((gen_now, lanes_now), (gen_max, lanes_max)) = (node.current(), node.max());
            if required && !a.integrated {
                assert!(
                    gen_now.is_some()
                        && lanes_now.is_some()
                        && gen_max.is_some()
                        && lanes_max.is_some(),
                    "{}: incomplete link {:?}",
                    a.name,
                    (gen_now, lanes_now, gen_max, lanes_max)
                );
            }
            if let (Some(now), Some(max)) = (gen_now, gen_max) {
                assert!(now <= max, "{}: Gen{now} above Gen{max}", a.name);
            }
            if let (Some(now), Some(max)) = (lanes_now, lanes_max) {
                assert!(now <= max, "{}: x{now} above x{max}", a.name);
            }
        }
        assert!(!required || checked > 0, "no adapter to check");
    }

    /// Every AMD adapter matches an ADLX GPU by PnP instance ID, and what ADLX
    /// reports for it is in a plausible range. Skips where ADLX does not load,
    /// which is every machine without an AMD driver; set
    /// `GPUR_REQUIRE_AMD_WINDOWS=1` on one with it, and a missing library, an
    /// unmatched AMD adapter, one with no power reading, or no adapter at all
    /// reporting a hotspot and a memory temperature becomes a failure. The
    /// temperatures are required of some adapter rather than each, because an
    /// APU reports neither and the memory heuristic cannot always tell one.
    #[test]
    fn live_adlx_matches_every_amd_adapter() {
        let required = std::env::var_os("GPUR_REQUIRE_AMD_WINDOWS").is_some();
        let Some(adlx) = Adlx::load() else {
            assert!(
                !required,
                "GPUR_REQUIRE_AMD_WINDOWS is set, but ADLX did not load"
            );
            eprintln!("skipping: ADLX did not load");
            return;
        };
        let nodes = pcie::nodes();
        let mut checked = 0;
        let (mut hotspot, mut memory) = (false, false);
        for a in enum_adapters().into_iter().filter(|a| a.vendor_id == AMD) {
            let Some(gpu) = nodes
                .iter()
                .find(|(luid, _)| *luid == a.luid)
                .and_then(|(_, node)| adlx.gpu(node.instance_id()))
            else {
                assert!(!required, "{}: no ADLX GPU matches it", a.name);
                continue;
            };
            let r = adlx.read(gpu);
            if required {
                assert!(
                    r.power_w.or(r.board_power_w).is_some(),
                    "{}: no power",
                    a.name
                );
            }
            hotspot |= r.hotspot_c.is_some();
            memory |= r.memory_c.is_some();
            for (what, c) in [("hotspot", r.hotspot_c), ("memory", r.memory_c)] {
                if let Some(c) = c {
                    assert!(c <= 150.0, "{}: {what} {c} °C", a.name);
                }
            }
            for w in [r.power_w, r.board_power_w].into_iter().flatten() {
                assert!(w <= 1000.0, "{}: {w} W", a.name);
            }
            checked += 1;
        }
        assert!(!required || checked > 0, "no AMD adapter to check");
        assert!(!required || hotspot, "no AMD adapter reports a hotspot");
        assert!(
            !required || memory,
            "no AMD adapter reports a memory temperature"
        );
    }

    #[test]
    #[ignore = "requires live Windows GPU adapters and PDH counters"]
    fn live_hardware_identity_and_memory() {
        let adapters = enum_adapters();
        assert!(!adapters.is_empty(), "DXGI must enumerate actual hardware");
        let mut backend = probe(&[]).expect("PDH must initialize on real hardware");
        std::thread::sleep(std::time::Duration::from_secs(1));
        let snapshots = backend.poll().expect("live PDH collection");
        assert_eq!(snapshots.len(), adapters.len());
        for (snapshot, adapter) in snapshots.iter().zip(&adapters) {
            assert_eq!(
                snapshot.device_id.as_deref(),
                Some(adapter.luid_key.as_str())
            );
            assert_eq!(snapshot.name, adapter.name);
            assert_eq!(snapshot.vram_total_bytes, Some(adapter.vram_total));
            assert!(adapter.vram_total > 0);
            let used = snapshot
                .vram_used_bytes
                .expect("adapter memory must have a reading");
            assert!(
                used <= adapter.vram_total,
                "memory reading exceeds selected pool"
            );
        }
        assert!(
            snapshots
                .iter()
                .any(|s| s.vram_used_bytes.is_some_and(|v| v > 0)),
            "live desktop GPU must have a nonempty memory allocation"
        );
    }
}
