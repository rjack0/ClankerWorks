# ClankerWorks

**ClankerWorks is an agent-native engineering system for designing the machines that make other machines.** It builds on the open-source Rust CAD application [SolidCraft](https://github.com/tangency-labs/solidcraft) and its SolidCore geometry kernel, extending them into an environment where a person or an AI agent can specify, develop, inspect, and improve mechanical designs.

The larger aim is recursive: use a small, well-chosen set of tools and machines to produce more of the parts, tooling, and machines needed for manufacturing. The digital system should compound in the same way. Each reusable engineering calculation, modeling operation, manufacturing capability, or faster feedback loop should make the next design easier to create and verify.

## What the system is being built to do

An agent or engineer should be able to express an engineering objective, turn it into an editable parametric model and assembly, and carry a change through its consequences. For example, changing a spindle load should update the associated calculations, shaft and bearing interfaces, geometry, checks, bill of materials, and manufacturing and inspection requirements—or clearly identify what remains unresolved.

The intended output is a traceable engineering package: native editable CAD, assemblies, calculations, material and purchased-part choices, drawings, bills of materials, manufacturing routes, inspection requirements, evidence, and explicit assumptions. Physical qualification and manufacturing readiness require their own evidence; a plausible model or a passed software check alone is not enough.

ClankerWorks also aims to make the design environment itself faster and easier for agents to use: persistent programmatic sessions, structured commands and results, revision-aware changes, verifiable state, reusable engineering operators, and short edit–run–inspect loops. The desktop application remains important for people to inspect and edit designs, including alongside reference images.

## Current state

This repository is **work in progress**, not a finished autonomous machine-design or manufacturing system. It contains the existing SolidCraft application and geometry kernel alongside experimental engineering and agent tooling. Current work includes:

- A headless entry point over the existing SolidCraft CLI and MCP implementation in [`crates/solidcraft-headless`](crates/solidcraft-headless).
- Engineering graphs, mechanical calculations, transactional checks, evidence and manufacturing experiments in [`crates/engine`](crates/engine), [`crates/machines-core`](crates/machines-core), and [`tools/agent-observe`](tools/agent-observe).
- An experimental fast core in [`crates/solidcraft-fast-core`](crates/solidcraft-fast-core), containing selected extracted geometry, expression, sketch-solver, topology, and BOM code. It does **not** yet replace the complete CAD engine.
- Test fixtures and sample outputs under [`tools/bench`](tools/bench) and [`outputs`](outputs). These are development evidence and examples, not released manufacturing packages.

Some paths have been tested individually, including native solid editing and save/reopen through the headless CLI. Full application parity, complete machine engineering packages, and the desired fast clean-build and end-to-end performance targets remain work to be demonstrated.

## Build and explore

This is a Rust workspace. To build the existing headless entry point from the repository root:

```sh
cargo build --profile machines-fast -p solidcraft-headless
```

The entry point delegates to SolidCraft's existing CLI, including its headless MCP server. For the underlying application's command and scripting interfaces, see [`docs/scripts.md`](docs/scripts.md), [`docs/mcp.md`](docs/mcp.md), and [`docs/features.md`](docs/features.md). The desktop and other application targets remain in [`apps/`](apps/).

## Origin and license

ClankerWorks builds on [SolidCraft](https://github.com/tangency-labs/solidcraft) and the included SolidCore project. The code is available under the repository's existing [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) license terms; see the repository's attribution and third-party license files for included material.
