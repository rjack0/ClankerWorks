#!/usr/bin/env python3
"""Build and inspect a representative toothed spindle assembly, not a design certification."""
import argparse,json,math,subprocess,time
from pathlib import Path

def c(command,**params):return {'command':command,'params':params}
def run(cli,commands,out,name,extra=[]):
 request=out/(name+'-request.json');result=out/(name+'-results.json');request.write_text(json.dumps({'commands':commands},indent=2))
 t=time.perf_counter();p=subprocess.run([cli,'run',str(request),'--results','--json-out',str(result),*extra],capture_output=True,text=True,timeout=180)
 if p.returncode:raise RuntimeError(name+': '+p.stderr[-6000:])
 r=json.loads(result.read_text());return (r['results'] if isinstance(r,dict) else r),(time.perf_counter()-t)*1000

def main():
 p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--out-dir',required=True,type=Path);p.add_argument('--phase',type=float,default=0);p.add_argument('--center',type=float,default=45.05);a=p.parse_args();out=a.out_dir;out.mkdir(parents=True,exist_ok=False)
 commands=[c('parameters.add',name='shaft_od',expression='20 mm'),c('solid.cylinder',radius='shaft_od/2',height=150,body_name='Shaft')]
 for name,z in [('FrontBearing',20),('RearBearing',100)]:
  commands += [c('solid.cylinder',radius='shaft_od/2 + 8 mm',height=15,base=[0,0,z],operation='new',body_name=name),c('solid.cylinder',radius='shaft_od/2 + 0.1 mm',height=17,base=[0,0,z-1],operation='cut',targets=[name])]
 commands += [c('solid.cylinder',radius='shaft_od/2 + 16 mm',height=110,base=[0,0,10],operation='new',body_name='Housing'),c('solid.cylinder',radius='shaft_od/2 + 8.1 mm',height=112,base=[0,0,9],operation='cut',targets=['Housing'])]
 for name,body,ground in [('Base','Housing',True),('Spindle','Shaft',False),('BearingFront','FrontBearing',False),('BearingRear','RearBearing',False)]:commands += [c('component.create',name=name,parent='root',activate=False,grounded=ground),c('component.move_bodies',bodies=[body],component=name)]
 commands += [c('occurrence.ground',occurrence='Base:1',grounded=True),c('gear.insert',name='DriveGear',module=2,teeth=30,face_width=10,bore_diameter=20.2,flank_points=3),c('gear.insert',name='FollowerGear',module=2,teeth=15,face_width=10,bore_diameter=8,flank_points=3),c('occurrence.move',occurrence='DriveGear:1',translate=[0,0,125]),c('occurrence.move',occurrence='FollowerGear:1',translate=[a.center,0,125]),c('occurrence.move',occurrence='FollowerGear:1',axis=[0,0,1],angle=a.phase,origin=[a.center,0,125]),c('component.capture_position')]
 for name,x,y,z,kind in [('SpindleJoint','Base','Spindle',0,'revolute'),('FrontSeat','Base','BearingFront',20,'rigid'),('RearSeat','Base','BearingRear',100,'rigid'),('DriveSeat','Spindle','DriveGear',125,'rigid')]:commands.append(c('joint.as_built',type=kind,name=name,a=x,b=y,at={'occurrence':x,'point':[0,0,z],'z':[0,0,1]}))
 commands += [c('joint.as_built',type='revolute',name='FollowerJoint',a='Base',b='FollowerGear',at={'occurrence':'Base','point':[a.center,0,125],'z':[0,0,1]}),c('joint.gear',a='SpindleJoint',b='FollowerJoint',ra=30,rb=15),c('joint.list'),c('assembly.bom')]
 baseline=out/'spindle_20.sc';created,build_ms=run(a.cli,commands,out,'build',['--save',str(baseline)])
 state=created[-2];assert not state['errors'] and not state['conflicts'] and not state['floating'],state
 checks=[c('parameters.change',name='shaft_od',expression='22 mm'),c('gear.edit',component='DriveGear',bore_diameter=22.2),c('joint.drive',joint='SpindleJoint',value=30),c('joint.list'),c('occurrence.properties',occurrence='Spindle:1'),c('assembly.bom'),c('inspect.interference',budget_s=20,skip_within='occurrence')]
 changed=out/'spindle_22.sc';r,change_ms=run(a.cli,checks,out,'change',['--in',str(baseline),'--save',str(changed)])
 j={x['name']:x for x in r[3]['joints']};assert abs(j['SpindleJoint']['values'][0]['value']-30)<1e-7 and abs(j['FollowerJoint']['values'][0]['value']+60)<1e-7
 assert not r[3]['errors'] and not r[3]['conflicts'] and not r[3]['floating']
 shaft=next(x for x in r[4]['bodies'] if x['name']=='Shaft');assert math.isclose(shaft['bbox']['max'][0]-shaft['bbox']['min'][0],22,abs_tol=1e-5)
 reopen,_=run(a.cli,[c('joint.drive',joint='SpindleJoint',value=15),c('joint.list')],out,'reopen',['--in',str(changed)])
 jr={x['name']:x for x in reopen[1]['joints']};assert abs(jr['FollowerJoint']['values'][0]['value']+30)<1e-7
 outdata={'status':'pass' if r[6]['count']==0 and r[6]['pairs_not_checked']==0 else 'interference_or_unchecked','body_definitions':len(r[5]['rows']),'shaft_diameter_mm':[20,22],'gear_bore_mm':[20.2,22.2],'gear_teeth':[30,15],'center_distance_mm':a.center,'nominal_pitch_center_mm':45,'joint_deg':[30,-60],'reopen_deg':[15,-30],'build_ms':build_ms,'change_ms':change_ms,'interference_count':r[6]['count'],'unchecked_pairs':r[6]['pairs_not_checked'],'interferences':r[6]['interferences'],'scope':'conceptual geometry and kinematics; no validated tooth contact, bearing dynamics, load/stress, tolerance, manufacturing or physical performance'}
 (out/'summary.json').write_text(json.dumps(outdata,indent=2));print(json.dumps(outdata))
if __name__=='__main__':main()
