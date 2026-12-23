# Intel device-wide engine busy from the i915/xe perf PMU

2026-12-01

Deferred by the owner. Utilization comes from fdinfo, so it is unknown where
gpur can see no client (another user's processes). The PMU gives render, video
and copy busy and RC6 residency for the whole device, which would fill
`utilization_pct` there.

It needs `CAP_PERFMON` or root (`perf_event_paranoid` is 2 by default) and
`perf_event_open` through `libc`, which the Linux build already depends on.
Worth doing as a privileged fallback beside the root-only RAPL power;
unprivileged runs would not change.
