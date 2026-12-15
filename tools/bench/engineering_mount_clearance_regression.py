"""Reproduce an axis-only false positive on a blind mounting hole."""
import argparse, json, math, os, sys
from pathlib import Path
sys.path.insert(0, os.environ.get('SOLIDCRAFT_AGENT_DIR', str(Path(__file__).resolve().parents[1]/'agent-observe')))
from engineering_intent_bridge import Bridge, ToolError

def main():
    p=argparse.ArgumentParser();p.add_argument('--cli',required=True);a=p.parse_args()
    b=Bridge(a.cli,None,None,None)
    try:
        commands=[{'command':'solid.box','params':{'length':100,'width':60,'height':6,'corner':[-50,-30,0],'body_name':'Mount'}},
                  {'command':'solid.cylinder','params':{'base':[0,0,-1],'radius':8,'height':8,'operation':'cut','targets':['Mount']}},
                  {'command':'solid.cylinder','params':{'base':[-40,0,-1],'radius':3,'height':8,'operation':'cut','targets':['Mount']}},
                  {'command':'solid.cylinder','params':{'base':[40,0,3],'radius':3,'height':4,'operation':'cut','targets':['Mount']}},
                  {'command':'solid.cylinder','params':{'base':[20,20,3],'radius':3,'height':4,'operation':'cut','targets':['Mount']}}]
        requirements=[{'kind':'body_bounds','feature_id':1,'body_name':'Mount','min_mm':[-50,-30,0],'max_mm':[50,30,6],'tolerance_mm':0.0001},
                      {'kind':'body_volume','feature_id':1,'body_name':'Mount','equals_mm3':(100*60-math.pi*(8**2+2*3**2))*6,'tolerance_mm3':0.0001}]
        for x,radius in [(0,8),(-40,3),(40,3)]:
            requirements.append({'kind':'cylinder_axis','feature_id':1,'body_name':'Mount','center_xy_mm':[x,0],'radius_mm':radius,'z_mm':[0,6],'tolerance_mm':0.0001})
        requirements.append({'kind':'cylinder_clear','feature_id':1,'body_name':'Mount','center_xy_mm':[40,0],'radius_mm':3,'z_mm':[0,6]})
        try:
            r=b.act({'action':'edit','commands':commands,'requirements':requirements})
        except ToolError as error:
            r=error.result
        assert isinstance(r,dict), f'expected structured transaction receipt, received {r!r}'
        assert r['status']=='rolled_back' and any(c['kind']=='cylinder_clear' and not c['passed'] for c in r['checks']),r
        inspected=b.act({'action':'inspect'});assert len(inspected['bodies'])==0,inspected
        print(json.dumps({'status':'pass','blind_hole':'refused','rollback':'pass'},indent=2))
    finally:b.close()

if __name__=='__main__':main()
