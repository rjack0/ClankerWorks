"""Exercise editable mounting plate and fixed bolt pattern around a reactive shaft.

Fixture dimensions are illustrative, not a structural or fastener design.
"""
import argparse, json, math, os, shutil, sys, tempfile
from pathlib import Path
sys.path.insert(0, os.environ.get('SOLIDCRAFT_AGENT_DIR', str(Path(__file__).resolve().parents[1]/'agent-observe')))
from engineering_intent_bridge import Bridge, ToolError

def main():
    p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--design',required=True);a=p.parse_args()
    with tempfile.TemporaryDirectory(prefix='shaft-mount-',dir='/private/tmp') as folder:
        design=Path(folder)/'shaft.sc';shutil.copyfile(a.design,design)
        b=Bridge(a.cli,str(design),'load','shaft_od')
        def execute(command,params): return b.call('execute',{'command':command,'params':params})
        def check_mount(probe, wrong_hole=False):
            shaft=b.act({'action':'verify'});assert shaft['status']=='pass',shaft
            od=shaft['manufacturing_requirements']['inspection']['outside_diameter_nominal_mm']
            inner=od/2+8.1;volume=(100*60-math.pi*inner**2-2*math.pi*3**2)*6
            checks=[{'kind':'body_bounds','feature_id':fid,'body_name':'MountPlate','min_mm':[-50,-30,4],'max_mm':[50,30,10],'tolerance_mm':0.0001},
                    {'kind':'body_volume','feature_id':fid,'body_name':'MountPlate','equals_mm3':volume,'tolerance_mm3':0.0001}]
            for x,r in [(0,inner),(-40,3),(41 if wrong_hole else 40,3)]:
                checks.append({'kind':'cylinder_axis','feature_id':fid,'body_name':'MountPlate','center_xy_mm':[x,0], 'radius_mm':r,'z_mm':[4,10],'tolerance_mm':0.0001})
            return b.act({'action':'edit','commands':[{'command':'parameters.change','params':{'name':'mount_probe','expression':str(probe)}}],'requirements':checks}),od
        try:
            execute('parameters.add',{'name':'mount_probe','expression':'0'})
            plate=execute('solid.box',{'length':100,'width':60,'height':6,'corner':[-50,-30,4],'operation':'new','body_name':'MountPlate'})
            fid=plate['feature']
            for x,r in [(0,'shaft_od/2 + 8.1 mm'),(-40,3),(40,3)]:
                execute('solid.cylinder',{'base':[x,0,3],'radius':r,'height':8,'operation':'cut','targets':['MountPlate']})
            before,od0=check_mount(1);assert before['status']=='committed' and all(c['passed'] for c in before['checks']),before
            change=b.act({'action':'set_load','value':8,'unit':'kN'});assert change['status']=='committed',change
            after,od1=check_mount(2);assert after['status']=='committed' and od1>od0 and all(c['passed'] for c in after['checks']),after
            revision_before=b.call('execute',{'command':'document.revision','params':{}})['revision']
            try: check_mount(3,True);raise AssertionError('bad bolt position accepted')
            except ToolError as e: assert e.result['status']=='rolled_back',e.result
            revision_after=b.call('execute',{'command':'document.revision','params':{}})['revision']
            assert revision_before==revision_after,(revision_before,revision_after)
            b.act({'action':'save'})
        finally:b.close()
        b=Bridge(a.cli,str(design),'load','shaft_od')
        try:
            reopened,od2=check_mount(4)
            assert reopened['status']=='committed' and math.isclose(od1,od2,abs_tol=0.0001),reopened
            print(json.dumps({'status':'pass','initial_diameter_mm':od0,'changed_diameter_mm':od1,
                'checks_per_case':len(after['checks']),'offset_bolt_check':'rolled_back','saved_reopen':'pass',
                'limits':'plate face-axis, volume and bounds checks; no fastener sizing, joint contact, structural strength, face extent or through-hole proof'},indent=2))
        finally:b.close()

if __name__=='__main__':main()
