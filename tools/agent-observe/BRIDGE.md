# Engineering agent bridge

`engineering_intent_bridge.py` runs a warm headless SolidCraft MCP session and accepts newline-delimited JSON. `observe_engineering` reads the document, shaft verification and an optional declared manufacturing plan while checking the revision before and after. An unknown verification remains unknown.

`preview_batch` takes `commands` (1–128 native command objects) and `expect` (at least one of `volume_mm3`, `bodies`, or `bbox`). It uses the native batch dry run, requires the requested expectation to pass, requires rollback, and checks that the document revision did not change.

`apply_checked_batch` accepts the same fields. It first runs that preview, checks the document revision, takes a native checkpoint, then applies the commands with native batch rollback enabled and the same expectations. A successful result contains preview and commit receipts plus before/after revisions. On a reported commit failure it attempts checkpoint restoration and reports `rolled_back` only when the engine confirms restoration; `restore_failed` requires inspection. A lost connection or response leaves the outcome unknown and requires inspection before retrying. This wrapper does not establish atomicity against transport loss or concurrent external writers. Checks establish only the supplied measurements, not detailed topology or physical fitness.

Example: `{"action":"apply_checked_batch","commands":[{"command":"solid.box","params":{"length":10,"width":8,"height":4}}],"expect":{"volume_mm3":320,"bodies":1}}`

`engineering_episode` remains the stricter atomic option for its supported commands and typed postconditions. The general batch path supports more native modeling commands, including sketches, but its guarantees are the ones above.

`apply_profile_batch` is the faster restricted alternative for exactly four steps: `sketch.create` with only an `XY`, `XZ`, or `YZ` plane; `sketch.line` with only points; `sketch.finish` with no parameters; and `solid.extrude` with only `distance` and `operation: "new"`. It requires the same `expect` measurement object as `apply_checked_batch`, executes once under a checkpoint, and attempts restoration on reported failure. It does not run the separate preview. The same lost-response, concurrency, limited-measurement, and physical-validity limits apply.

`discover` exposes the running server's read-only catalog: `{"action":"discover","kind":"version"}`, `{"action":"discover","kind":"tools"}`, `{"action":"discover","kind":"find","query":"extrude"}`, and `{"action":"discover","kind":"describe","query":"solid.extrude"}`. The version's commit is only the reported source commit; it does not prove that uncommitted source changes match the running binary.

For the representative nailer fixture, `{"action":"set_nailer_length","value":88.9,"unit":"mm"}` (also accepts `in`) changes the named nail-length parameter under a checkpoint, checks declared geometry and slider limits, and reports before/after native BOM quantities plus provisional manufacturing dimensions. Its 50.8–88.9 mm domain and geometric assumptions apply only to the generated fixture; it does not verify physical nail feed or safety behavior. Explicit transcript phrases such as “set the nail length to 3.5 inches” dispatch the same action. The warm voice session accepts an audio file, and desktop targeting may be requested with `--connect`; continuous microphone input and actual desktop integration require separate verification.

## Declarative parameter programs

`execute_program` accepts an explicitly identified document and base revision, one or more existing user length parameters, and dimensioned assertions. For example:

```json
{"action":"execute_program","program":{"document":"DOCUMENT_ID","revision":42,"changes":[{"parameter":"nail_L","value":88.9,"unit":"mm"}],"assertions":{"version":1,"constraints":[{"id":"stroke","left":{"ref":"stroke"},"right":{"op":"add","args":[{"ref":"nail_L"},{"ref":"stroke_margin"}]},"tolerance":{"value":0.000001,"unit":"mm"}}]}}}
```

Supported expression operations are add and subtract; quantities support mm, in, N, kN and scalar, while changed parameters currently must be existing user-defined lengths. The bridge validates and snapshots, changes parameters, re-reads and evaluates assertions, then either returns a receipt or restores after a reported failure. It is a multi-call prototype, not an atomic transaction: concurrent writers or lost transport require inspection. Assertions only check what the caller specifies; they do not establish geometry, physical performance, or manufacturing validity. Desktop mode requires the pinned document to be visible.

`nailer_air.py` separately reads a saved native model and computes a conditional quasi-static ideal-gas pressure/work screen from explicitly supplied scenario inputs. It does not model valve flow, impact dynamics, leakage, cycle time or physical performance.

## Microphone capture prototype

`engineering_microphone.py` continuously captures PCM from a selected macOS AVFoundation input through `ffmpeg`, segments utterances after a configurable silence, and feeds them to one warm `engineering_voice_session.py` process. For example, run with `--session tools/agent-observe/engineering_voice_session.py --model MODEL.pt --cli CLI --connect 127.0.0.1:7878`; use `--design FILE.sc` instead for headless work. `--device :0`, `--threshold`, and `--silence-ms` configure capture. The capture queue is bounded; a dropped utterance is reported.

Capture and segmentation have simulated-stream tests. The current session transcribes each completed utterance, not streaming partial words, and still recognizes only its narrow explicit grammar. An actual microphone, real user speech, the desktop target, and end-to-end latency remain unverified. The available environment's AVFoundation device listing reported no audio devices.

## Remaining nails in the integrated concept

For a design made by `tools/bench/engineering_nailer_integrated_feed.py`, the bridge accepts `{"action":"set_nailer_remaining","count":40}` or a transcript such as “set the remaining nails to forty.” It checks the capacity and native BOM, changes the count, and checks pusher movement against the declared 4 mm pitch and 25° layout (or the model's changed pitch). The count range is 0 through current capacity. At zero, the fixture suppresses its nail geometry and pattern and marks the template occurrence as reference so the native BOM has no nail row; refilling restores them. The empty state and refill have been tested across save/reopen. The action is a checkpointed multi-call prototype, not atomic against concurrent writers or lost transport, and it does not verify spring force, feed contact, or physical performance. `tools/bench/engineering_nailer_feed_voice_fixture.py` tests changes and rollback on a supplied model without saving it.

## Feed-force scenario

`screen_nailer_feed` accepts a `spec` with `preload_n`, `rate_n_per_mm`, `fixed_drag_n`, `drag_per_nail_n`, `safety_factor`, and `max_force_n`. It reads the native count, capacity and pitch and evaluates all nonempty counts with a declared linear spring and drag model. `set_nailer_remaining` may also take the same `feed_spec`, returning the revised scenario screen in the commit receipt. Inputs are hypothetical unless independently measured; the conditional result does not establish physical feed, contact, spring geometry, impact, or safety. A failed screen is reported as a failed analysis, not a rollback of the geometric change.

## Live nailer package

`observe_nailer_package` reads one document revision and returns native fixture geometry, BOM, feed state, candidate operations and inspection characteristics, with an optional `feed_spec` scenario. It checks document/revision consistency before returning. The worklist contains provisional lower-bound dimensions where available; it is not a released drawing or verified route. Materials, tolerances, tooling, inspection uncertainty, physical operation and manufacturing feasibility remain unknown.

## Native program experiment

`execute_native_program` compiles a supported version-1 dimensional parameter program into a single `engineering_episode` call. Each changed parameter receives an explicit native length check; each assertion must compare a named length parameter with a formula whose references can be projected from the changed inputs. Dependency metadata and supported native expressions are used to recompute affected values; unsupported expressions and cycles are refused. The bridge first checks that the running server advertises native `parameter_length`; older binaries are refused before mutation.

The compiler and old-backend refusal are tested. The updated engine's native parameter requirement and full transaction have not yet been demonstrated in a current-source executable; until those tests pass, this action is experimental. It checks declared numerical lengths and optional explicit native geometry requirements; it does not establish complete geometry, physics, or manufacturing.

Length-valued fields in an `execute_native_program` geometry requirement may contain `{"expr": ...}` expressions using typed quantities, parameter references, add, subtract, and multiplication or division by a scalar. They are evaluated against the proposed changes before the native call; affected references are projected through supported native expressions, while unsupported syntax and cycles are refused. The compiled check is an ordinary native geometry requirement. On the prior native executable, a nail-length change matched a computed cylinder bounding box and an intentionally wrong box rolled back; the combined new native parameter-and-geometry action still requires its current-source runtime test.

## Persistent native program definitions

`store_native_program` validates a named program against the current document and stores its definition under `org.solidcraft.agent.programs` in native document metadata. Save the document to persist it. `prepare_saved_native_program` reloads the definition, binds it to the current document/revision, optionally substitutes values for the same parameter names, and recalculates its requirements using current dependencies. `execute_saved_native_program` additionally requests execution through the compatible native episode backend.

The stored definition is not an execution or verification result. Metadata updates are multiple bridge calls, not compare-and-swap against concurrent writers. Replay requires a server advertising native parameter checks; tests on the older backend verify save/reopen/rebinding and refusal before mutation, not native replay.

## Persistent native modeling templates

`store_episode_template` stores a bounded template with typed, range-checked inputs, reviewed native commands and native requirements in document metadata. `execute_episode_template` substitutes current inputs and submits all operations and checks as one revision-checked `engineering_episode`. The caller must save the document to persist the definition. An executable shaft fixture is `tools/bench/engineering_episode_template_fixture.py`.

Template inputs use mm, in or scalar values; expressions allow bounded arithmetic. Geometry requirements referring to feature IDs currently require the caller to supply the correct feature ID: feature identifiers may differ after rollback or in a different document. Template storage is multiple calls, not concurrency-safe, and a successful geometry check is not a physical design or manufacturing verification.
