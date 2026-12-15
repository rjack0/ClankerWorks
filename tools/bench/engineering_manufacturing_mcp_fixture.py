"""Exercise revision-linked turned-stock planning against a real copied shaft."""
import argparse, json, os, shutil, sys, tempfile
from pathlib import Path
sys.path.insert(0, os.environ.get('SOLIDCRAFT_AGENT_DIR', str(Path(__file__).resolve().parents[1]/'agent-observe')))
from engineering_intent_bridge import Bridge

def main():
    p=argparse.ArgumentParser()
    p.add_argument('--cli',required=True);p.add_argument('--design',required=True)
    a=p.parse_args()
    spec={'material':'steel (fixture assumption)','stock_diameter_mm':31,'stock_length_mm':180,
        'radial_allowance_mm':1,'facing_allowance_mm':2,'grip_length_mm':20,
        'machine_max_diameter_mm':60,'machine_max_workpiece_length_mm':200,
        'od_tolerance_mm':0.1,'length_tolerance_mm':0.2,'bore_tolerance_mm':None,
        'inspection_uncertainty_mm':0.02,'turning_tooling':True,'boring_tooling':None,'workholding':True}
    with tempfile.TemporaryDirectory(prefix='manufacturing-shaft-',dir='/private/tmp') as folder:
        design=Path(folder)/'shaft.sc';shutil.copyfile(a.design,design)
        bridge=Bridge(a.cli,str(design),'load','shaft_od')
        try:
            before=bridge.act({'action':'plan_shaft_manufacture','spec':spec})
            assert before['status']=='conditional_pass',before
            changed=bridge.act({'action':'set_load','value':8,'unit':'kN'})
            assert changed['status']=='committed',changed
            after=bridge.act({'action':'plan_shaft_manufacture','spec':spec})
            assert after['status']=='fail' and 'stock_diameter' in after['failed'],after
            assert before['revision'] != after['revision'] and before['nominal_mm']['outside_diameter'] < after['nominal_mm']['outside_diameter']
            missing=spec.copy();missing['workholding']=None
            gap=bridge.act({'action':'plan_shaft_manufacture','spec':missing})
            assert 'workholding' in gap['unknown'],gap
            print(json.dumps({'status':'pass','before':before,'after':after,'missing_workholding':gap['unknown']},indent=2))
        finally:bridge.close()

if __name__=='__main__':main()
