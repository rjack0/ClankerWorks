#!/usr/bin/env python3
"""Check parameter propagation and saved joint movement for a conceptual nailer."""
import argparse,json,math,subprocess
from pathlib import Path
def cmd(command,**params):return {'command':command,'params':params}
def run(cli,args):
 p=subprocess.run([cli,*args],text=True,capture_output=True,timeout=90)
 if p.returncode:raise RuntimeError(p.stderr+'\n'+p.stdout)
 return p.stdout
def main():
 p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--dir',type=Path,required=True);a=p.parse_args();d=a.dir.resolve()
 baseline=d/'nailer_50_8.sc';change=d/'nailer_88_9.sc';src=d/'change_check.json';res=d/'change_results.json'
 src.write_text(json.dumps({'commands':[cmd('joint.list'),cmd('joint.drive',joint='PistonTravel',value=-96.9),cmd('joint.list'),cmd('occurrence.properties',occurrence='Piston:1'),cmd('occurrence.properties',occurrence='Driver:1'),cmd('joint.drive',joint='PistonTravel',value=-110),cmd('joint.drive',joint='PistonTravel',value=0),cmd('joint.list'),cmd('assembly.bom')]}))
 run(a.cli,['run',str(src),'--in',str(baseline),'--param','nail_L=88.9 mm','--results','--timings','--json-out',str(res),'--save',str(change)])
 states=json.loads(res.read_text())['results'];initial,drive,driven,piston,driver,limited,reset,reset_state,bom=states
 assert not initial['errors'] and not initial['conflicts'] and not initial['floating'],initial
 assert drive['moved'] and not drive.get('held'),drive
 j={x['name']:x for x in driven['joints']}['PistonTravel'];assert math.isclose(j['values'][0]['value'],-96.9,abs_tol=1e-7),j
 assert not driven['errors'] and not driven['conflicts'] and not driven['floating'],driven
 assert limited['held'] and math.isclose(limited['values'][0]['value'],-96.9,abs_tol=1e-7),limited
 assert reset['moved'] and len(bom['rows'])==15,(reset,bom)
 m0=json.loads(run(a.cli,['eval',str(baseline)]));m1=json.loads(run(a.cli,['eval',str(change)]))
 assert len(m0['bodies'])==len(m1['bodies'])==sum(row['count'] for row in bom['rows']) and all(not x.get('error') for x in m1['timeline']),m1
 before={x['name']:x for x in m0['bodies']};after={x['name']:x for x in m1['bodies']}
 def span(body,axis):return body['bbox']['max'][axis]-body['bbox']['min'][axis]
 for name in ('CylinderLiner','DriverBlade','MagazineRail','Fastener'):
  expected_delta=38.1*(math.cos(math.radians(25)) if name in ('MagazineRail','Fastener') else 1.)
  assert math.isclose(span(after[name],2)-span(before[name],2),expected_delta,abs_tol=1e-5),(name,before[name]['bbox'],after[name]['bbox'])
 assert math.isclose(span(before['PistonHead'],0),39.6,abs_tol=1e-5) and math.isclose(span(after['PistonHead'],0),39.6,abs_tol=1e-5)
 f=.70e6*math.pi*.04**2/4
 summary={'status':'pass','components':len(bom['rows']),'joints':len(initial['joints']),'baseline_nail_mm':50.8,'changed_nail_mm':88.9,'stroke_mm':[58.8,96.9],
  'changed_axial_spans_mm':{name:[span(before[name],2),span(after[name],2)] for name in ('CylinderLiner','DriverBlade','MagazineRail','Fastener')},
  'piston_joint_driven_mm':j['values'][0]['value'],'out_of_range_request_mm':-110,'held_at_limit_mm':limited['values'][0]['value'],'ideal_force_n':f,'ideal_constant_pressure_work_j':[f*.0588,f*.0969],
  'saved_baseline':str(baseline),'saved_changed':str(change),
  'limits':'conceptual geometry only; no verified interference, pressure, driver impact, feed, interlock, manufacturing, real material, or physical testing'}
 (d/'verification_summary.json').write_text(json.dumps(summary,indent=2)+'\n');print(json.dumps(summary))
if __name__=='__main__':main()
