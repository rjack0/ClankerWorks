import argparse,json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'agent-observe'))
from engineering_intent_bridge import Bridge
p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--design',required=True);a=p.parse_args()
b=Bridge(a.cli,a.design,None,None)
spec={'preload_n':8.,'rate_n_per_mm':.02,'fixed_drag_n':1.,'drag_per_nail_n':.02,'safety_factor':2.,'max_force_n':20.}
try:
 data=[]
 for n in (80,40,0):
  if n!=80:
   changed=b.act({'action':'set_nailer_remaining','count':n,'feed_spec':spec});assert changed['status']=='committed' and changed['feed_screen']['status']=='conditional_pass'
   assert (changed['feed_screen']['current'] is None) if n==0 else changed['feed_screen']['current']['remaining']==n
  r=b.act({'action':'screen_nailer_feed','spec':spec});assert r['screen']['status']=='conditional_pass';assert r['native']['fastener_quantity']==n
  assert (r['screen']['current'] is None) if n==0 else (r['screen']['current']['remaining']==n)
  data.append(r)
 bad=b.act({'action':'screen_nailer_feed','spec':{**spec,'fixed_drag_n':20.}});assert bad['screen']['status']=='fail'
 print(json.dumps({'pass':data,'high_drag':bad},indent=2))
finally:b.close()
