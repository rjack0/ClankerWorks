#!/usr/bin/env python3
"""Revision-linked, idealized pneumatic drive screening for a native nailer design.

A finite sealed ideal gas expands quasi-statically behind a piston. Results are *not* tool impact,
cycle time, air consumption, seal, fatigue, or pneumatic system validation.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path
import subprocess
import tempfile


def number(name, value, *, minimum=None, strict=False):
    if isinstance(value, bool) or not isinstance(value, (float, int)) or not math.isfinite(value):
        raise ValueError(f'{name} must be finite numeric')
    if minimum is not None and (value <= minimum if strict else value < minimum):
        raise ValueError(f'{name} outside valid range')
    return float(value)


def ideal_expansion(*, bore_mm, stroke_mm, gauge_pa, ambient_pa, initial_volume_cm3,
                    gamma, resisting_force_n=0, required_work_j=None):
    bore = number('bore_mm', bore_mm, minimum=0, strict=True) * 1e-3
    stroke = number('stroke_mm', stroke_mm, minimum=0, strict=True) * 1e-3
    gauge = number('gauge_pa', gauge_pa, minimum=0)
    ambient = number('ambient_pa', ambient_pa, minimum=0, strict=True)
    v0 = number('initial_volume_cm3', initial_volume_cm3, minimum=0, strict=True) * 1e-6
    k = number('gamma', gamma, minimum=1)
    resistance = number('resisting_force_n', resisting_force_n, minimum=0)
    if required_work_j is not None:
        required_work_j = number('required_work_j', required_work_j, minimum=0)
    area = math.pi*bore*bore/4
    p0 = ambient+gauge
    # The gas pressure falls as the cylinder extends. Stop the ideal expansion at
    # ambient-plus-specified opposing force: the zero-net-force position under this quasi-static model; real momentum is not modeled.
    stop_pressure = ambient + resistance/area
    if p0 <= stop_pressure:
        stop_m = 0.0
    else:
        stop_m = v0*math.expm1(math.log(p0/stop_pressure)/k)/area
    travel = max(0., min(stroke,stop_m))
    ratio = area*travel/v0
    p1 = p0 * math.exp(-k*math.log1p(ratio))
    if abs(k-1.) < 1e-9:
        pressure_integral = p0*v0*math.log1p(ratio)
    else:
        pressure_integral = p0*v0*(-math.expm1((1.-k)*math.log1p(ratio)))/(k-1.)
    gas_work = pressure_integral-ambient*area*travel
    net_work = max(0.,gas_work-resistance*travel)
    full = travel >= stroke-1e-12
    comparison = None if required_work_j is None else (full and net_work >= required_work_j)
    return {
        'model': 'quasi-static uniform sealed ideal gas, polytropic, opposing constant force',
        'input': {'bore_mm':bore_mm,'stroke_mm':stroke_mm,'gauge_pa':gauge_pa,'ambient_pa':ambient_pa,
                  'initial_volume_cm3':initial_volume_cm3,'gamma':gamma,'resisting_force_n':resistance,'required_work_j':required_work_j},
        'effective_area_mm2':area*1e6,
        'initial_absolute_pressure_pa':p0,'end_absolute_pressure_pa':p1,
        'initial_gauge_force_n':gauge*area,'end_gauge_force_n':(p1-ambient)*area,
        'actual_travel_mm':travel*1000,'full_stroke_under_assumed_resistance':full,
        'net_work_after_constant_resistance_j':net_work,
        'required_work_met_under_ideal_assumptions':comparison,
        'scope':'screen only; quasi-static ideal uniform pressure, no valve flow, heat-transfer history, leakage, piston mass, impact, seal friction, rebound, air consumption or physical certification',
    }


def native_snapshot(cli, design):
    source=design.read_bytes(); digest=hashlib.sha256(source).hexdigest()
    with tempfile.TemporaryDirectory(prefix='nailer_air_') as tmp:
        tmp=Path(tmp); inp=tmp/'query.json'; out=tmp/'result.json'
        inp.write_text(json.dumps({'commands':[{'command':'parameters.list','params':{}},{'command':'document.revision','params':{}}]}))
        result=subprocess.run([str(cli),'run',str(inp),'--in',str(design),'--results','--json-out',str(out)],capture_output=True,text=True,timeout=90)
        if result.returncode: raise RuntimeError('native CLI failed: '+result.stderr[-2000:])
        response=json.loads(out.read_text()); response=response.get('results') if isinstance(response,dict) else response
        if not isinstance(response,list) or len(response)!=2: raise ValueError('unexpected native response')
        vals={}
        for name in ('nail_L','stroke','bore'):
            matches=[p for p in response[0]['parameters'] if p.get('name')==name]
            if len(matches)!=1 or matches[0].get('error') or matches[0].get('unit')!='mm':raise ValueError('invalid native parameter '+name)
            vals[name]=number(name,matches[0]['value'],minimum=0,strict=True)
        if hashlib.sha256(design.read_bytes()).hexdigest()!=digest:raise RuntimeError('saved design changed while reading; retry')
        return {'file':str(design.resolve()),'sha256':digest,'native_revision':response[1],'parameters_mm':vals}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--cli',required=True,type=Path);p.add_argument('--design',required=True,type=Path)
    p.add_argument('--gauge-pa',required=True,type=float);p.add_argument('--ambient-pa',type=float,default=101325.)
    p.add_argument('--initial-volume-cm3',required=True,type=float);p.add_argument('--gamma',type=float,default=1.4)
    p.add_argument('--resisting-force-n',type=float,default=0.);p.add_argument('--required-work-j',type=float)
    p.add_argument('--output',required=True,type=Path);args=p.parse_args()
    native=native_snapshot(args.cli,args.design)
    model=ideal_expansion(bore_mm=native['parameters_mm']['bore'],stroke_mm=native['parameters_mm']['stroke'],
        gauge_pa=args.gauge_pa,ambient_pa=args.ambient_pa,initial_volume_cm3=args.initial_volume_cm3,
        gamma=args.gamma,resisting_force_n=args.resisting_force_n,required_work_j=args.required_work_j)
    result={'schema_version':1,'status':'conditional_screen','native_design':native,'drive_screen':model,
        'assumptions':['effective pressure area equals bore area','initial volume and pressure are explicit scenario values, not inferred from CAD',
                       'resistance is constant and supplied by caller','fixture geometry is conceptual'],
        'not_verified':['chamber volume','piston seal geometry','valve and port flow','thermodynamic exponent',
                        'drive force history','actual nail work','safety','physical performance']}
    args.output.write_text(json.dumps(result,indent=2,allow_nan=False)+'\n')
    print(json.dumps({'status':result['status'],'design_sha256':native['sha256'],'output':str(args.output),'stroke_mm':native['parameters_mm']['stroke'],'net_work_j':model['net_work_after_constant_resistance_j']}))
if __name__=='__main__':main()
