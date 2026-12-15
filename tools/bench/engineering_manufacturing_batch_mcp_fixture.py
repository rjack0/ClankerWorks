"""Check bulk declared-stock screening against one live shaft revision."""
import argparse,json,sys,time
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'agent-observe'))
from engineering_intent_bridge import Bridge
def main():
 p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--design',required=True);a=p.parse_args()
 spec={'material':'steel fixture assumption','stock_diameter_mm':32,'stock_length_mm':180,'radial_allowance_mm':1,'facing_allowance_mm':2,'grip_length_mm':20,'machine_max_diameter_mm':60,'machine_max_workpiece_length_mm':200,'od_tolerance_mm':0.1,'length_tolerance_mm':0.2,'bore_tolerance_mm':None,'inspection_uncertainty_mm':0.02,'turning_tooling':True,'boring_tooling':None,'workholding':True}
 options=[{**spec,'stock_diameter_mm':d} for d in ([25,32,35,28]*250)]
 b=Bridge(a.cli,a.design,'load','shaft_od')
 try:
  start=time.perf_counter();out=b.act({'action':'screen_shaft_manufacturing','specs':options});ms=(time.perf_counter()-start)*1000
  single=b.act({'action':'plan_shaft_manufacture','spec':options[0]})
  assert out['count']==1000 and out['conditional_pass']==500 and out['failed']==500 and out['unknown']==0,out
  assert out['outcomes'][0]['status']==single['status'] and out['revision']==single['revision'],out
  print(json.dumps({'status':'pass','count':out['count'],'conditional_pass':out['conditional_pass'],'failed':out['failed'],'elapsed_ms':ms,'revision':out['revision'],'limits':'one warm run; declared stock and capability screen only'}))
 finally:b.close()
if __name__=='__main__':main()
