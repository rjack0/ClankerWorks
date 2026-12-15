#!/usr/bin/env python3
"""Verify parameterized standalone nail-feed concept against native CAD measurements."""
import argparse, hashlib, json, math, subprocess, tempfile
from pathlib import Path

def run(args):
 p=subprocess.run(args,text=True,capture_output=True,timeout=120)
 if p.returncode: raise RuntimeError(p.stderr[-3000:])
 return p.stdout

def main():
 p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--design',required=True,type=Path);p.add_argument('--output',required=True,type=Path);a=p.parse_args()
 original=a.design.read_bytes();cases=[]
 with tempfile.TemporaryDirectory(prefix='feed_verify_') as temp:
  temp=Path(temp);request=temp/'request.json';request.write_text(json.dumps({'commands':[{'command':'parameters.list'},{'command':'assembly.bom'},{'command':'joint.list'},{'command':'inspect.interference','params':{'budget_s':20,'skip_within':'occurrence'}}]}))
  for count in (80,79,40,1):
   result=temp/f'{count}.json';design=temp/f'{count}.sc'
   run([a.cli,'run',str(request),'--in',str(a.design),'--param',f'nail_remaining={count}','--results','--json-out',str(result),'--save',str(design)])
   data=json.loads(result.read_text());data=data.get('results') if isinstance(data,dict) else data
   pars,bom,joints,check=data; values={p['name']:p['value'] for p in pars['parameters'] if not p.get('error')}
   assert math.isclose(values['pusher_x'],-13.7-4*(count-1),abs_tol=1e-7),values
   assert math.isclose(values['ribbon_L'],322.3-4*(count-1),abs_tol=1e-7),values
   assert next(r['count'] for r in bom['rows'] if r['definition']=='Fastener')==count
   assert not joints['errors'] and not joints['conflicts']
   assert check['count']==0 and check['pairs_not_checked']==0 and not check['budget_exceeded'] and not check['truncated'],check
   evaluated=json.loads(run([a.cli,'eval',str(design)]));bodies={b['name']:b for b in evaluated['bodies']}
   assert len(bodies)==count+4 and not any(t.get('error') for t in evaluated['timeline'])
   front=bodies['Pusher']['bbox']['max'][0];last_nail_left=-4-4*(count-1)-1.5
   assert math.isclose(last_nail_left-front,.2,abs_tol=1e-6),(front,last_nail_left)
   cases.append({'remaining':count,'pusher_front_mm':front,'last_nail_left_mm':last_nail_left,'gap_mm':last_nail_left-front,'spring_ribbon_length_mm':values['ribbon_L'],'native_bodies':len(bodies),'interference_count':check['count'],'unchecked_pairs':check['pairs_not_checked'],'save_reopen':'pass'})
 if a.design.read_bytes()!=original:raise RuntimeError('source design changed while checking')
 result={'status':'pass','source_sha256':hashlib.sha256(original).hexdigest(),'cases':cases,'limits':'Isolated straight-feed geometric concept only: not integrated into nailer, and zero-nail state unsupported by current pattern; no physical spring force, feed contact, indexing, fastener collation, durability, or safety validation.'}
 a.output.write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result))
if __name__=='__main__':main()
