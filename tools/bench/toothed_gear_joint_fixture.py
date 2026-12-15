#!/usr/bin/env python3
"""Verify generated gear components, linked joints, edit and fresh-process reopen."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import time


def cmd(command,**params): return {'command':command,'params':params}


def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--cli',required=True);args=parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='solidcraft-toothed-gears-') as tmp:
        out=Path(tmp)
        def run(name,commands,extra=()):
            script=out/f'{name}.json';result=out/f'{name}-result.json';script.write_text(json.dumps({'commands':commands}))
            start=time.perf_counter();p=subprocess.run([args.cli,'run',str(script),'--results','--json-out',str(result),*extra],capture_output=True,text=True,timeout=120)
            if p.returncode: raise RuntimeError(p.stderr)
            return json.loads(result.read_text()),(time.perf_counter()-start)*1000
        commands=[cmd('component.create',name='Base',parent='root',activate=False,grounded=True),cmd('occurrence.ground',occurrence='Base:1',grounded=True),
            cmd('gear.insert',name='DriveGear',module=2,teeth=30,face_width=10,bore_diameter=20,flank_points=3),
            cmd('gear.insert',name='FollowerGear',module=2,teeth=15,face_width=10,bore_diameter=8,flank_points=3),
            cmd('occurrence.move',occurrence='FollowerGear:1',translate=[45,0,0]),cmd('component.capture_position'),
            cmd('joint.as_built',type='revolute',name='Drive',a='Base',b='DriveGear',at={'occurrence':'Base','point':[0,0,0],'z':[0,0,1]}),
            cmd('joint.as_built',type='revolute',name='Follower',a='Base',b='FollowerGear',at={'occurrence':'Base','point':[45,0,0],'z':[0,0,1]}),
            cmd('joint.gear',a='Drive',b='Follower',ra=30,rb=15),cmd('joint.drive',joint='Drive',value=30),cmd('joint.list'),
            cmd('gear.edit',component='DriveGear',bore_diameter=22),cmd('joint.list')]
        model=out/'gears.sc';results,build_ms=run('build',commands,['--save',str(model)])
        first,second,edited=results[2],results[3],results[11]
        assert first['pitch_diameter']==60 and second['pitch_diameter']==30
        assert first['component']==edited['component'] and first['occurrence']==edited['occurrence']
        def check(state,drive,follower):
            assert not state['errors'] and not state['conflicts'] and not state['floating'],state
            joints={x['name']:x for x in state['joints']}
            assert abs(joints['Drive']['values'][0]['value']-drive)<1e-8
            assert abs(joints['Follower']['values'][0]['value']-follower)<1e-8
            assert abs(state['links'][0]['ratio']+2)<1e-8
        check(results[10],30,-60);check(results[12],30,-60)
        reopened,reopen_ms=run('reopen',[cmd('joint.drive',joint='Drive',value=15),cmd('joint.list')],['--in',str(model)])
        check(reopened[1],15,-30)
        print(json.dumps({'status':'pass','drive_teeth':30,'follower_teeth':15,'pitch_diameters_mm':[60,30],
            'center_distance_mm':45,'joint_ratio':-2,'before_and_after_edit_deg':[30,-60],
            'fresh_process_deg':[15,-30],'build_edit_save_ms':build_ms,'reopen_drive_check_ms':reopen_ms,
            'binary_sha256':hashlib.sha256(Path(args.cli).read_bytes()).hexdigest(),
            'limits':'kinematic joint coupling only; no verified tooth contact, collision, loading, fatigue or manufacturing'},indent=2))


if __name__=='__main__':main()
