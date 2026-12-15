import argparse,json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'agent-observe'))
from engineering_intent_bridge import Bridge
p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--design',required=True);a=p.parse_args()
b=Bridge(a.cli,a.design,None,None)
spec={'preload_n':8.,'rate_n_per_mm':.02,'fixed_drag_n':1.,'drag_per_nail_n':.02,'safety_factor':2.,'max_force_n':20.}
try:
 results=[]
 for count,length in ((80,50.8),(40,88.9),(0,88.9)):
  if count!=80:assert b.act({'action':'set_nailer_remaining','count':count})['status']=='committed'
  if length!=50.8 and count==40:assert b.act({'action':'set_nailer_length','value':length,'unit':'mm'})['status']=='committed'
  r=b.act({'action':'observe_nailer_package','feed_spec':spec});assert r['status']=='observed' and r['design']['parameters_mm']['nail_L']==length
  parts={x['component']:x for x in r['manufacturing']['components']};assert ('Fastener' in parts)==(count>0)
  if count:assert parts['Fastener']['quantity']==count and parts['Fastener']['specified_length_mm']==length
  assert abs(parts['Cylinder']['minimum_blank_length_mm']-(length+36))<1e-7
  assert r['feed_screen']['status']=='conditional_pass';results.append(r)
 print(json.dumps(results,indent=2))
finally:b.close()
