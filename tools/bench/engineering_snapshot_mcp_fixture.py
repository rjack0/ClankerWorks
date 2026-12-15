import argparse,json,sys,time
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'agent-observe'))
from engineering_intent_bridge import Bridge
def main():
 p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--design',required=True);a=p.parse_args()
 spec={'material':'steel fixture assumption','stock_diameter_mm':32,'stock_length_mm':180,'radial_allowance_mm':1,'facing_allowance_mm':2,'grip_length_mm':20,'machine_max_diameter_mm':60,'machine_max_workpiece_length_mm':200,'od_tolerance_mm':0.1,'length_tolerance_mm':0.2,'bore_tolerance_mm':None,'inspection_uncertainty_mm':0.02,'turning_tooling':True,'boring_tooling':None,'workholding':True}
 b=Bridge(a.cli,a.design,'load','shaft_od')
 try:
  t=time.perf_counter();r=b.act({'action':'observe_engineering','spec':spec});elapsed=(time.perf_counter()-t)*1000
  assert r['status']=='observed' and r['verification']['status']=='pass' and r['manufacturing']['status']=='conditional_pass',r
  assert r['revision']==r['verification']['revision']==r['manufacturing']['revision'] and any(x['name']=='Shaft' for x in r['design']['bodies']),r
  print(json.dumps({'status':'pass','document':r['document'],'revision':r['revision'],'body_count':len(r['design']['bodies']),'verification':r['verification']['status'],'manufacturing':r['manufacturing']['status'],'elapsed_ms':elapsed,'limits':'one warm run; physical assumptions unverified'}))
 finally:b.close()
if __name__=='__main__':main()
