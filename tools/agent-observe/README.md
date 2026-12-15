# Agent observation prototype

`python3 tools/agent-observe/observe.py status --binary /absolute/path/to/solidcraft-cli`
prints source and binary fingerprints plus the last recorded build and check. `watch`
prints updated JSON snapshots every two seconds (stop with Ctrl-C). Set
`SOLIDCRAFT_OBSERVE_STATE` to an explicit local JSON path to relocate the state.

To record a command, run `python3 tools/agent-observe/observe.py run --kind check -- COMMAND ARGS...`.
For builds, add `--kind build --binary /absolute/path/to/output` before `-- COMMAND ...`.
Commands run directly, without a shell. The JSON state records the command, timing,
exit code, fingerprints before/after, and output binary hash. A `running` record
left after the observer dies is not proof the child is still running.

This is a local prototype: it does not attach to an existing process, track CAD
model validity, or prove loaded runtime identity. Source hashing excludes ignored
files and external inputs, and source can change and revert while building. A
matching observation is not a hermetic build attestation; an arbitrary successful
command also does not prove it produced the binary. Check model requirements via
SolidCraft's engine and independently verify properties appropriate to the task.
