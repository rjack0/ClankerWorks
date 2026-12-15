#!/usr/bin/env python3
"""Generate and check a parametric mechanical layout, not a validated machine."""
import argparse, json, math, os, subprocess, time
from pathlib import Path

E, L, DELTA, RATIO = 210000., 150., 0.005, 0.5

def diameter(load):
    return (64*load*L**3/(3*math.pi*E*DELTA*(1-RATIO**4)))**0.25

def cmd(command, **params):
    return {'command': command, 'params': params}

def ring(name, outer, inner, z, length):
    return [cmd('solid.cylinder', radius=outer, height=length, base=[0,0,z], operation='new', body_name=name),
            cmd('solid.cylinder', radius=inner, height=length+2, base=[0,0,z-1], operation='cut', targets=[name])]

commands = [cmd('parameters.add', name='shaft_od', expression=f'{diameter(1000):.12f} mm')]
commands += ring('Shaft', 'shaft_od/2', 'shaft_od/4', 0, 150)
commands += ring('BearingFront', 'shaft_od/2 + 8.1 mm', 'shaft_od/2 + 0.1 mm', 20, 15)
commands += ring('BearingRear', 'shaft_od/2 + 8.1 mm', 'shaft_od/2 + 0.1 mm', 90, 15)
commands += ring('Housing', 'shaft_od/2 + 16.2 mm', 'shaft_od/2 + 8.2 mm', 10, 110)
commands += ring('GearBlank', 'shaft_od/2 + 20 mm', 'shaft_od/2 + 0.1 mm', 125, 20)
def run(cli, args):
    start = time.perf_counter()
    p = subprocess.run([cli, *args], text=True, capture_output=True)
    ms = (time.perf_counter()-start)*1000
    if p.returncode:
        raise RuntimeError(f'{args}: {p.stderr}\n{p.stdout}')
    return p.stdout, ms

def verify(model, od):
    r=od/2
    expected={'Shaft':(r,r/2,0,150), 'BearingFront':(r+8.1,r+0.1,20,15),
              'BearingRear':(r+8.1,r+0.1,90,15), 'Housing':(r+16.2,r+8.2,10,110),
              'GearBlank':(r+20,r+0.1,125,20)}
    actual={b['name']:b for b in model['bodies']}
    assert set(actual)==set(expected), (actual.keys(),expected.keys())
    assert all(not x.get('error') for x in model['timeline']), model['timeline']
    checks={}
    for name,(ro,ri,z,h) in expected.items():
        body=actual[name]; box=body['bbox']
        assert body['closed'], name
        target_min=[-ro,-ro,z]; target_max=[ro,ro,z+h]
        bbox_error=max(abs(a-b) for a,b in zip(box['min']+box['max'],target_min+target_max))
        expected_volume=math.pi*(ro*ro-ri*ri)*h
        volume_error=abs(body['volume_mm3']-expected_volume)
        assert bbox_error < 1e-5 and volume_error < 1e-4, (name,bbox_error,volume_error)
        checks[name]={'bbox_error_mm':bbox_error,'volume_error_mm3':volume_error,'closed':True}
    clearances={'shaft_to_bearing_radial_mm': expected['BearingFront'][1]-expected['Shaft'][0],
                'bearing_to_housing_radial_mm': expected['Housing'][1]-expected['BearingFront'][0],
                'shaft_to_gear_radial_mm': expected['GearBlank'][1]-expected['Shaft'][0],
                'housing_to_gear_axial_mm':expected['GearBlank'][2]-(expected['Housing'][2]+expected['Housing'][3])}
    assert all(x > 0 for x in clearances.values()), clearances
    checks['nominal_clearances']=clearances
    return checks

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cli', default=os.environ.get('SOLIDCRAFT_CLI','solidcraft-cli'), help='CLI executable; defaults to SOLIDCRAFT_CLI or solidcraft-cli in PATH')
    parser.add_argument('--out-dir', required=True, type=Path, help='New directory to create for this run; existing paths are never overwritten')
    args=parser.parse_args()
    args.out_dir.mkdir(parents=True, exist_ok=False)
    output=args.out_dir.resolve()
    script=output/'fixture.json'
    script.write_text(json.dumps({'commands':commands}, indent=2)+'\n')
    saved=output/'assembly_1000n.sc'
    _, build_ms=run(args.cli,['run',str(script),'--save',str(saved),'--quiet'])
    baseline_text, baseline_ms=run(args.cli,['eval',str(saved)])
    changed_text, changed_ms=run(args.cli,['eval',str(saved),'--param',f'shaft_od={diameter(2000)} mm'])
    changed_saved=output/'assembly_2000n.sc'
    _, changed_save_ms=run(args.cli,['run','--in',str(saved),'--param',f'shaft_od={diameter(2000)} mm','--save',str(changed_saved),'--quiet'])
    persisted_text, persisted_ms=run(args.cli,['eval',str(changed_saved)])
    baseline, changed=json.loads(baseline_text),json.loads(changed_text)
    result={'model':'illustrative coaxial parametric layout; not a working gearbox',
      'assumptions':{'load':'ideal transverse end load on fixed cantilever; shaft support here is not modeled by that equation',
                     'E_N_per_mm2':E,'length_mm':L,'deflection_limit_mm':DELTA,'bore_to_od_ratio':RATIO,
                     'radial_fit_clearance_mm':0.1,'bearing':'featureless annular envelope, no rolling elements',
                     'gear':'featureless blank, no teeth or mating gear','housing':'annular envelope with no mounting or retainers'},
      'checks':'bbox, closure, analytic annular volume, timeline errors; analytic nominal radial and axial clearances',
      'build_and_save_wall_ms':build_ms,'reopen_eval_wall_ms':baseline_ms,'reopen_parameter_change_eval_wall_ms':changed_ms,
      'change_and_save_wall_ms':changed_save_ms,'reopen_changed_eval_wall_ms':persisted_ms,
      'cases':[{'load_n':1000,'shaft_od_mm':diameter(1000),'checks':verify(baseline,diameter(1000))},
               {'load_n':2000,'shaft_od_mm':diameter(2000),'checks':verify(changed,diameter(2000)),
                'persisted_checks':verify(json.loads(persisted_text),diameter(2000))}],
      'unverified':['bearing capacity and fits','actual interference and contact analysis','gear geometry and loading','stress, fatigue and deflection of this supported layout','material','thermal','manufacturing','assembly joints']}
    (output/'results.json').write_text(json.dumps(result,indent=2)+'\n')
    print(json.dumps(result,indent=2))
