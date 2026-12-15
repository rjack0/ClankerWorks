#!/usr/bin/env python3
"""Build and verify an illustrative native SolidCraft mechanism in a new directory."""
import argparse
import json
import math
import subprocess
import time
from pathlib import Path

def cmd(command, **params):
    return {'command': command, 'params': params}

def diameter(load):
    return (64*load*150**3/(3*math.pi*210000*0.005*(1-0.5**4)))**0.25

def ring(name, outer, inner, z, length):
    return [cmd('solid.cylinder',radius=outer,height=length,base=[0,0,z],operation='new',body_name=name),
            cmd('solid.cylinder',radius=inner,height=length+2,base=[0,0,z-1],operation='cut',targets=[name])]

def run(cli, args):
    start=time.perf_counter()
    result=subprocess.run([cli,*args],text=True,capture_output=True)
    elapsed=(time.perf_counter()-start)*1000
    if result.returncode:
        raise RuntimeError(f'command failed: {args}\n{result.stderr}\n{result.stdout}')
    return result.stdout, elapsed

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cli',required=True,help='Path to solidcraft-cli')
    parser.add_argument('--out-dir',required=True,type=Path,help='New output directory; existing paths are never overwritten')
    args=parser.parse_args()
    args.out_dir.mkdir(parents=True,exist_ok=False)
    out=args.out_dir.resolve()
    commands=[cmd('parameters.add',name='shaft_od',expression=f'{diameter(1000):.12f} mm')]
    commands+=ring('Shaft','shaft_od/2','shaft_od/4',0,150)
    commands+=ring('BearingFront','shaft_od/2 + 8.1 mm','shaft_od/2 + 0.1 mm',20,15)
    commands+=ring('BearingRear','shaft_od/2 + 8.1 mm','shaft_od/2 + 0.1 mm',90,15)
    commands+=ring('Housing','shaft_od/2 + 16.2 mm','shaft_od/2 + 8.2 mm',10,110)
    commands+=ring('GearBlank','shaft_od/2 + 20 mm','shaft_od/2 + 0.1 mm',125,20)
    commands.append(cmd('solid.cylinder',radius=20,height=15,base=[80,0,125],operation='new',body_name='FollowerBlank'))
    for component,bodies,grounded in [
        ('BaseComponent',['Housing'],True),('ShaftComponent',['Shaft'],False),
        ('BearingFrontComponent',['BearingFront'],False),('BearingRearComponent',['BearingRear'],False),
        ('GearComponent',['GearBlank'],False),('FollowerComponent',['FollowerBlank'],False)]:
        commands.append(cmd('component.create',name=component,parent='root',activate=False,grounded=grounded))
        commands.append(cmd('component.move_bodies',bodies=bodies,component=component))
    commands.append(cmd('occurrence.ground',occurrence='BaseComponent:1',grounded=True))
    for name,a,b,point,kind in [
        ('Spindle','BaseComponent','ShaftComponent',[0,0,0],'revolute'),
        ('BearingFrontSeat','BaseComponent','BearingFrontComponent',[0,0,20],'rigid'),
        ('BearingRearSeat','BaseComponent','BearingRearComponent',[0,0,90],'rigid'),
        ('GearSeat','ShaftComponent','GearComponent',[0,0,125],'rigid'),
        ('Follower','BaseComponent','FollowerComponent',[80,0,125],'revolute')]:
        commands.append(cmd('joint.as_built',type=kind,name=name,a=a,b=b,at={'occurrence':a,'point':point,'z':[0,0,1]}))
    commands.append(cmd('joint.gear',a='Spindle',b='Follower',ra=40,rb=20))
    script=out/'build.json'
    script.write_text(json.dumps({'commands':commands},indent=2)+'\n')
    baseline=out/'baseline.sc'
    _,build_ms=run(args.cli,['run',str(script),'--save',str(baseline),'--quiet','--timings','--json-out',str(out/'build_results.json')])
    checks=[cmd('joint.list'),cmd('joint.drive',joint='Spindle',value=30),cmd('joint.list'),
            cmd('occurrence.properties',occurrence='GearComponent:1'),
            cmd('occurrence.properties',occurrence='FollowerComponent:1'),
            cmd('joint.drive',joint='Spindle',value=0),cmd('joint.list')]
    check_script=out/'reopen_check.json'
    check_script.write_text(json.dumps({'commands':checks},indent=2)+'\n')
    changed=out/'changed.sc'
    _,change_ms=run(args.cli,['run',str(check_script),'--in',str(baseline),'--param',f'shaft_od={diameter(2000)} mm',
                              '--results','--timings','--json-out',str(out/'reopen_results.json'),'--save',str(changed)])
    initial,drive,state,gear,follower,reset,reset_state=json.loads((out/'reopen_results.json').read_text())['results']
    assert drive['moved'] and reset['moved']
    assert not state['conflicts'] and not state['floating'] and not state['errors']
    assert len(state['fixed'])==2
    joints={j['name']:j for j in state['joints']}
    assert abs(joints['Spindle']['values'][0]['value']-30)<1e-8
    assert abs(joints['Follower']['values'][0]['value']+60)<1e-8
    assert abs(state['links'][0]['ratio']+2)<1e-8
    assert abs(gear['placement']['world']['angle_deg']-30)<1e-8
    assert abs(follower['placement']['world']['angle_deg']-60)<1e-8
    assert follower['placement']['world']['axis'][2]<-0.999999
    assert all(abs(j['values'][0]['value'])<1e-8 for j in reset_state['joints'] if j['name'] in ('Spindle','Follower'))
    eval_output,eval_ms=run(args.cli,['eval',str(changed)])
    model=json.loads(eval_output)
    shaft=next(b for b in model['bodies'] if b['name']=='Shaft')
    actual=shaft['bbox']['max'][0]-shaft['bbox']['min'][0]
    assert abs(actual-diameter(2000))<1e-5,(actual,diameter(2000))
    assert all(not x.get('error') for x in model['timeline'])
    summary={'result':'pass','changed_shaft_od_expected_mm':diameter(2000),'changed_shaft_od_measured_mm':actual,
             'driver_deg':30,'follower_deg':-60,'gear_occurrence_angle_deg':gear['placement']['world']['angle_deg'],
             'ratio':-2,'fixed_occurrences':state['fixed'],'floating':state['floating'],'conflicts':state['conflicts'],
             'build_save_wall_ms':build_ms,'changed_reopen_drive_reset_save_wall_ms':change_ms,'changed_saved_eval_wall_ms':eval_ms,
             'limitations':['illustrative design, not validated mechanical equipment',
                 'hypothetical kinematic link; blank sizes and center distance do not represent meshing gear teeth',
                 'bearing envelopes rigidly seated to housing, no internal bearing kinematics',
                 'no physical, stress, contact, manufacturing or durability verification']}
    (out/'verified_summary.json').write_text(json.dumps(summary,indent=2)+'\n')
    print(json.dumps(summary,indent=2))

if __name__=='__main__':
    main()
