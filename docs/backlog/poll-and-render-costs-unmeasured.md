# Poll and render costs have never been measured

2026-08-02

The performance reviews counted work by reading the code. Not measured:

- NVML round-trip time per call, and per-frame render time.
- The `/proc` walk: the only figure is the code's own (4.2 ms over 588 pids).
- What moving the walk to a worker thread bought: keystrokes no longer queue
  behind it because `App::poll` no longer walks, not from anything timed. The
  case that motivated it, a node with 10k processes at `--tick-ms 100`, has
  never been run.
- PDH instance counts on a busy Windows machine.
- How many users `get_user_by_id` scans on a large host.
