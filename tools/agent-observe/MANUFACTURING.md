# Declared turned-shaft planning

Send an `engineering_intent_bridge.py` JSON line with action `plan_shaft_manufacture` and a `spec` object containing every field below. Use `null` for unknown values. Numeric dimensions and uncertainty are in millimetres; tolerances are symmetric ± values. The bridge revalidates the saved shaft against the current document revision before planning. It does not alter the model.

```json
{"action":"plan_shaft_manufacture","spec":{"material":"steel (declared)","stock_diameter_mm":31,"stock_length_mm":180,"radial_allowance_mm":1,"facing_allowance_mm":2,"grip_length_mm":20,"machine_max_diameter_mm":60,"machine_max_workpiece_length_mm":200,"od_tolerance_mm":0.1,"length_tolerance_mm":0.2,"bore_tolerance_mm":null,"inspection_uncertainty_mm":0.02,"turning_tooling":true,"boring_tooling":null,"workholding":true}}
```

All values are declarations, including machine envelope and tooling availability. The planner checks nominal sizes and declared allowances, produces an indicative operation order, and labels each requirement `conditional_pass`, `fail`, or `unknown`. It does not validate machine accuracy, material properties, workholding geometry, cutting access, surface finish, measurement procedure, CAM, actual inspection, or manufacture. A later model edit requires a fresh plan; the returned document and revision identify which model was evaluated.
The agent bridge accepts `{"action":"screen_shaft_manufacturing","specs":[... ]}` with 1–1,000 complete manufacturing specs as defined above. It validates every spec before contacting SolidCraft, revalidates the current shaft once, then returns one indexed conditional-pass/fail/unknown result per spec, all tied to that document and revision. No candidate is edited and no cost or physical manufacturing result is inferred.
