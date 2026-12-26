//! Sensors an Intel iGPU shares with the CPU package it sits in.
//!
//! i915 and xe register hwmon for discrete cards only, so an integrated GPU
//! has no temperature or power reading of its own. Two host interfaces cover
//! it instead:
//!
//! - **Temperature:** coretemp's `Package id 0` sensor. The GPU sits on the
//!   same die (or package) as the cores, so this is the temperature it runs
//!   at, but it is shared: CPU load moves it as much as GPU load does.
//! - **Power:** the RAPL `uncore` power plane (PP1), which on client parts is
//!   the integrated graphics — the same counter `intel_gpu_top` reads through
//!   the `power/energy-gpu` perf event. The kernel makes `energy_uj` readable
//!   by root only, so an unprivileged gpur finds the domain but reads `None`.

use crate::backend::linux::{
    read_trim,
    read_u64,
};
use std::fs;
use std::path::{
    Path,
    PathBuf,
};

pub const HWMON_ROOT: &str = "/sys/class/hwmon";
pub const POWERCAP_ROOT: &str = "/sys/class/powercap";

/// The package's sensors, resolved once at probe.
#[derive(Debug, Default)]
pub struct HostSensors {
    /// coretemp `tempN_input` for `Package id 0`.
    pub pkg_temp: Option<PathBuf>,
    /// The same sensor's `tempN_crit`, TjMax: where the package throttles.
    pub pkg_temp_crit_c: Option<f64>,
    /// The RAPL graphics power plane.
    pub gpu_energy: Option<RaplDomain>,
}

/// A RAPL domain's cumulative energy counter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaplDomain {
    /// `energy_uj`, microjoules.
    pub energy: PathBuf,
    /// `max_energy_range_uj`: the counter wraps to 0 past this value.
    pub range_uj: Option<u64>,
}

impl HostSensors {
    pub fn discover(hwmon_root: &Path, powercap_root: &Path) -> Self {
        let pkg = package_temp(hwmon_root);
        HostSensors {
            pkg_temp_crit_c: pkg
                .as_ref()
                .and_then(|(_, crit)| read_u64(crit))
                .map(|v| v as f64 / 1000.0),
            pkg_temp: pkg.map(|(input, _)| input),
            gpu_energy: rapl_gpu_domain(powercap_root),
        }
    }

    pub fn temperature_c(&self) -> Option<f64> {
        read_u64(self.pkg_temp.as_deref()?).map(|v| v as f64 / 1000.0)
    }
}

/// coretemp's `Package id 0` input and crit files. coretemp registers one
/// hwmon per package and names each sensor in its `tempN_label`; the label,
/// not the index, is what the hwmon ABI promises to identify it.
fn package_temp(hwmon_root: &Path) -> Option<(PathBuf, PathBuf)> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(hwmon_root)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| read_trim(&p.join("name")).as_deref() == Some("coretemp"))
        .collect();
    dirs.sort();
    dirs.iter().find_map(|dir| {
        let mut labels: Vec<PathBuf> = fs::read_dir(dir)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("temp") && n.ends_with("_label"))
            })
            .collect();
        labels.sort();
        let label = labels
            .into_iter()
            .find(|p| read_trim(p).as_deref() == Some("Package id 0"))?;
        let stem = label.file_name()?.to_str()?.strip_suffix("_label")?;
        Some((
            dir.join(format!("{stem}_input")),
            dir.join(format!("{stem}_crit")),
        ))
    })
}

/// The RAPL `uncore` subdomain of package 0. Only the MSR interface
/// (`intel-rapl:N:M`) splits domains below the package; the MMIO one carries
/// the package alone. A machine with more than one `uncore` domain is a
/// multi-socket box with no integrated graphics to charge it to, so the
/// ambiguity resolves to None.
fn rapl_gpu_domain(powercap_root: &Path) -> Option<RaplDomain> {
    let mut found = fs::read_dir(powercap_root).ok()?.flatten().filter(|e| {
        let name = e.file_name();
        let name = name.to_string_lossy();
        name.strip_prefix("intel-rapl:")
            .is_some_and(|rest| rest.split(':').count() == 2)
            && read_trim(&e.path().join("name")).as_deref() == Some("uncore")
    });
    let dir = found.next()?.path();
    if found.next().is_some() {
        return None;
    }
    Some(RaplDomain {
        energy: dir.join("energy_uj"),
        range_uj: read_u64(&dir.join("max_energy_range_uj")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::linux::testing::Sandbox;

    fn write(p: &Path, v: &str) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, v).unwrap();
    }

    /// The label picks the package sensor, not the index, and only on a
    /// coretemp hwmon.
    #[test]
    fn the_package_sensor_is_found_by_label_not_by_index() {
        let root = Sandbox::new("intel-host-coretemp");
        write(&root.join("hwmon0/name"), "acpitz\n");
        write(&root.join("hwmon0/temp1_input"), "20000\n");
        write(&root.join("hwmon0/temp1_label"), "Package id 0\n");
        let ct = root.join("hwmon3");
        write(&ct.join("name"), "coretemp\n");
        write(&ct.join("temp2_label"), "Core 0\n");
        write(&ct.join("temp2_input"), "61000\n");
        write(&ct.join("temp2_crit"), "100000\n");
        write(&ct.join("temp7_label"), "Package id 0\n");
        write(&ct.join("temp7_input"), "84000\n");
        write(&ct.join("temp7_crit"), "105000\n");

        let s = HostSensors::discover(&root, &root.join("no-powercap"));
        assert_eq!(s.pkg_temp, Some(ct.join("temp7_input")));
        assert_eq!(s.temperature_c(), Some(84.0));
        assert_eq!(s.pkg_temp_crit_c, Some(105.0));
        assert_eq!(s.gpu_energy, None);
    }

    #[test]
    fn no_coretemp_means_no_temperature() {
        let root = Sandbox::new("intel-host-nocoretemp");
        write(&root.join("hwmon0/name"), "nvme\n");
        write(&root.join("hwmon0/temp1_label"), "Package id 0\n");
        write(&root.join("hwmon0/temp1_input"), "40000\n");
        let s = HostSensors::discover(&root, &root);
        assert_eq!(s.pkg_temp, None);
        assert_eq!(s.temperature_c(), None);
    }

    /// The layout of a Raptor Lake laptop: package, core and uncore under the
    /// MSR interface, psys beside them, and a package-only MMIO interface.
    #[test]
    fn the_uncore_subdomain_is_the_gpu_plane() {
        let root = Sandbox::new("intel-host-rapl");
        for (dir, name) in [
            ("intel-rapl:0", "package-0"),
            ("intel-rapl:0:0", "core"),
            ("intel-rapl:0:1", "uncore"),
            ("intel-rapl:1", "psys"),
            ("intel-rapl-mmio:0", "package-0"),
        ] {
            write(&root.join(dir).join("name"), &format!("{name}\n"));
        }
        write(
            &root.join("intel-rapl:0:1/max_energy_range_uj"),
            "262143328850\n",
        );
        let d = rapl_gpu_domain(&root).unwrap();
        assert_eq!(d.energy, root.join("intel-rapl:0:1/energy_uj"));
        assert_eq!(d.range_uj, Some(262_143_328_850));
    }

    /// Two sockets, two uncore planes, and no way to say which one an iGPU
    /// would sit in: none rather than a guess.
    #[test]
    fn two_uncore_domains_are_ambiguous() {
        let root = Sandbox::new("intel-host-rapl2");
        write(&root.join("intel-rapl:0:1/name"), "uncore\n");
        write(&root.join("intel-rapl:1:1/name"), "uncore\n");
        assert_eq!(rapl_gpu_domain(&root), None);
    }

    #[test]
    fn a_package_without_an_uncore_plane_has_no_gpu_power() {
        let root = Sandbox::new("intel-host-rapl0");
        write(&root.join("intel-rapl:0/name"), "package-0\n");
        write(&root.join("intel-rapl:0:0/name"), "core\n");
        write(&root.join("intel-rapl:0:1/name"), "dram\n");
        assert_eq!(rapl_gpu_domain(&root), None);
    }
}
