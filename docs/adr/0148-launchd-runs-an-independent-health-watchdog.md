# ADR-0148: launchd runs an independent health watchdog

## Context and options

KeepAlive restarts an exited server but cannot detect a hung HTTP loop or a disconnected runtime. A scheduler inside Remit cannot recover that same stopped process. A model or Mira automation would add a dependency to the recovery path. The owner's request is deterministic automatic recovery on this Mac, including health failures and intentional maintenance.

## Decision

A launchd StartInterval job runs `remit watchdog` every ten seconds. Its binary is a separately installed, verified copy, independent of replacement of the server's binary. The command probes loopback HTTP healthz without authentication and requires both HTTP/ok and runtime.connected. Its status document carries consecutive failures, the observed PID, startup readiness and the next retry time. The pure state machine is separate from process and HTTP I/O.

A new process gets ninety seconds to reach readiness. After it has been healthy, three unhealthy observations reserve one recovery attempt. The reservation is persisted before signalling, with backoff of thirty seconds doubling to five minutes; two continuous healthy minutes reset the backoff. Exit recovery remains launchd's KeepAlive with a thirty-second throttle. Recovery asks the loaded job to drain with SIGTERM; after fifteen seconds without a PID change it sends SIGKILL, then kickstarts the existing job. Persisted application state and rails are unchanged.

Maintenance is explicit: a marker file, a disabled job or an unloaded job suspends recovery. The watchdog never bootstraps an unloaded job, and checks those controls again before signalling or kickstarting. Maintainers place the marker before stopping the service. Killing a loaded job without maintenance is treated as a fault, as KeepAlive already does. Neither credentials nor owner sessions are read. The command does not roll back a binary, schema or data. Failed recovery leaves its reason and backoff in the status file and launchd log.

## Consequences

This is macOS process supervision, independent of Remit, Mira and models. Recovery still needs a working OS, launchd, watchdog binary, writable status directory and viable server binary. An unreadable status fails closed and is logged rather than silently discarding the backoff. The owner has an explicit maintenance procedure and can unload the watchdog itself.

## Revisit when

A Linux deployment needs its own supervisor adapter. Status/config integrity, file ownership enforcement and an independent alert destination belong at the named status, maintenance and process-command boundaries when further operational hardening is requested. The launchd control path must keep honoring intentional unload/disable; authentication, pause, stop and credentials remain Remit's existing deterministic rails. Review changes to those controls as rail changes.
