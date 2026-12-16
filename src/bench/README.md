# bench

The built-in performance benchmark: it measures the real product's own latency, throughput and resource use by running the actual server and the actual terminal front end end to end, launched on demand from the command line.

## 1. Responsibility

1. It owns a developer benchmark suite that stands up an isolated copy of the whole system, drives it through growing workloads, and reports latency, memory and CPU; it is the only place that binds the server and the front end together for measurement.
2. It is not a test framework, not a profiler of single functions, and not a shipped runtime feature: nothing in the product depends on it, and it never touches the user's real configuration, data or session state.

## 2. Design intent and principles

1. Measure the product, not a mock of it: the actual server process and the actual terminal front end are what run, so a number here is one a user would feel.
2. Separate the model from the app: a local zero-latency stand-in answers in the provider's protocol and streams its answer in chunks the way a real provider does, so the latency measured is the app's own and a repeat run reproduces on any machine.
3. Every run is an island: its own temporary configuration, storage, fixtures and server, so a benchmark never reads or writes what the user owns and a repeat run starts from zero.
4. One process per session: each simulated session runs as its own subprocess, so memory and CPU can be attributed to a session by the operating system rather than guessed.
5. Drive the terminal headless: the front end is stepped frame by frame in-process with events injected, so timing is not polluted by a real terminal or a multiplexer.

## 3. Deliberate non-goals and known limits

1. It measures the stand-in, never a real network or a real model; provider latency is out of scope by design.
2. Resource averages come from periodic sampling while peaks come from the operating system's own high-water figures, so both are best effort and platform specific; on an unsupported platform a run still completes but yields no memory or CPU figures.
3. It writes reports for a human and for comparison across runs; it does not gate a build, fail on a threshold, or run anywhere but when invoked.

## 4. Test rules

1. Startup: cold start measures spawning the server and a fresh terminal process up to its first frame, while warm start measures a fresh terminal process attaching to an already-running server.
2. Staged multi-process workload: several concurrent standalone terminal workers walk a series of request-count milestones, and between milestones each worker exits and resumes into a fresh process so resume first-frame latency is measured across growing histories.
3. Realistic traffic: the stand-in serves streamed responses over keep-alive connections with randomized tool chains, randomized long mixed-width output and compaction summaries, so tool loops, context growth and compaction all happen under load.
4. Sampling and reporting: each stage records UI frame latency, background samples for every process and a final idle probe that verifies no busy loop CPU remains on the heaviest session; the run ends with a written report for comparison and a terminal table for the current run.
5. Workload sizes and thresholds are tunable details rather than rules: the run shape stays the same across profiles and only the numbers differ.
