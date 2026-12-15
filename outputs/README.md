# Portal spindle subassembly (illustrative prototype)

Built from native SolidCraft features in `portal_subassembly.json`; `portal_subassembly.sc` is the editable design timeline and `portal_subassembly.step` is the neutral export. No existing CAD or STEP geometry was imported or copied.

## Assumed envelope and interfaces

- Units are millimetres. Main frame: 440 × 180 × 330 mm. Including fasteners: X ±220, Y ±90, Z −6 to 340 mm.
- Portal frame: 440 × 180 × 24 mm base; two 30 × 120 × 276 mm uprights on 380 mm centres; 440 × 120 × 30 mm crossbeam. Uprights meet the base at Z=24; crossbeam bottom meets the upright tops at Z=300. Through-bolt holes align across these mating surfaces.
- Two Ø20 X guide rails at Y=−25 and +25, Z=270, through Ø20.2 upright bores.
- A Ø24, 240 mm long Z spindle shaft and two Ø56 OD bearing rings with Ø24.6 bores; bearing locations Z=36–68 and 216–248.
- Lower bearing housing: Ø128 × 12 flange at Z=24, Ø84 sleeve from Z=36–68, Ø56.4 bearing seat, Ø24.6 shaft opening, and a retaining lip at Z=68–74 with Ø53 opening. The flange is mounted to the base by four through-bolt/washer/nut stacks.
- Upper bearing carrier: a 16 mm bridge from Z=200–216 joins both uprights into one native structural body. The bridge has the shaft opening, a joined Ø84 sleeve from Z=216–248, Ø56.4 bearing seat, and joined retaining lip at Z=248–254 with Ø53 opening.
- Four main frame through-bolt stacks clamp the upright/base and upright/crossbeam joints. Each has an Ø8 shank, socket head under the base, washer and round nut above the crossbeam. Four more through-bolt stacks attach the lower housing flange to the base.

All sizes are first-pass assumptions. The source requirements establish the portal-machine concept and broad manufacturing goal but do not specify loads, travel, accuracy, materials, bearing type, or interfaces. `Span`, `Height`, and `Depth` are editable parameters; the script rebuilt at a 1000 × 180 × 700 mm frame size with all features valid. Main portal crossbeam/upright geometry and bolt reliefs follow the parameters. Spindle, bearings, lower housing, upper bridge elevation, rail cross-sections/offsets, and member thicknesses remain fixed, so this is a frame resize demonstration, not a large-machine design. SolidCraft's default density is not a material selection.

## Geometry and load-path checks

The saved native design reopens with 33 closed analytic bodies, 107 model features, and no feature errors. The crossbeam now meets the upright tops at Z=300; the separate solids do not interpenetrate there. The upper support bridge and its bearing sleeve/retainer are boolean-joined to the two uprights, creating a continuous geometry load path into the frame. The lower housing sleeve is joined to its flange; the flange seats on the base and is clamped with four modeled fastener stacks. This geometry indicates a load path through the support pieces; it is not a structural validation.

Clearances and contacts checked from the exact feature dimensions:

- Shaft radius 12 mm to bearing bore radius 12.3 mm: 0.3 mm radial clearance.
- Bearing OD radius 28 mm to each housing seat radius 28.2 mm: 0.2 mm radial clearance.
- Bearing ring lower faces rest on the lower flange and upper bridge at Z=36 and Z=216. The integrated retainer lips meet the ring top faces at Z=68 and Z=248; their radius-26.5 openings overlap the Ø56 bearing OD radially by 1.5 mm to retain the rings axially.
- Shaft radius 12 mm to the flange and bridge shaft-opening radius 12.3 mm: 0.3 mm radial clearance; it also clears the larger retainer openings.
- Rail axes are 25.71 mm from the finite spindle's nearest point. Subtracting rail and spindle radii (10 + 12 mm) leaves 3.71 mm clearance.
- The rail surface bottoms at Z=260; the upper bearing retainer ends at Z=254, leaving 6 mm vertical clearance. Rails end at Z=280; the crossbeam starts at Z=300, leaving 20 mm.
- Rail bores radius 10.1 mm leave 0.1 mm radial clearance around the Ø20 rails. Frame and pedestal bolt shanks radius 4 mm pass through radius-4.25 holes, with 0.25 mm radial clearance. Pedestal washers clear the Ø42 housing sleeve by at least 0.62 mm radially.

The upper bridge spans `Span−30` and is joined into both uprights. Relief holes follow the frame through-bolt positions so the bridge does not refill their clearances. All bearing seats, retainers, through-holes and bolt components were rebuilt by the native CLI and appear in the reopened design.

## Limits

This is a small geometry prototype, not the complete seed portal machine or a qualified design. Bearing fits, preload, lubrication, seals, bearing selection, threads, thread engagement, nut locking, torque, fastener strength, bridge stiffness, rail restraint, spindle drive, carriage, foundation, manufacturing tolerances, drawings, structural analysis, and physical validation remain unresolved. The model shows nominal fit and contact geometry only; it does not establish load capacity or production readiness.
