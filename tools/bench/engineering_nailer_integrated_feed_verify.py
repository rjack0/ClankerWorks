#!/usr/bin/env python3
"""Verify a regenerated integrated nailer feed; no physical feed claim."""
import argparse,hashlib,json,math,subprocess,tempfile
from pathlib import Path

def run(args):
 p=subprocess.run(args,capture_output=True,text=True,timeout=120)
 if p.returncode:raise RuntimeError(p.stderr[-3000:])
 return p.stdout

def main():
 p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--design',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args();source=a.design.read_bytes();cases=[]
 with tempfile.TemporaryDirectory(prefix='integrated_feed_') as t:
  t=Path(t);req=t/'checks.json';req.write_text(json.dumps({'commands':[{'command':'parameters.list'},{'command':'assembly.bom'},{'command':'joint.list'},{'command':'inspect.interference','params':{'budget_s':20,'skip_within':'occurrence'}}]}))
  for count in (80,40,1):
   out=t/f'{count}.json';design=t/f'{count}.sc'
   run([a.cli,'run',str(req),'--in',str(a.design),'--param',f'nail_remaining={count}','--results','--json-out',str(out),'--save',str(design)])
   r=json.loads(out.read_text());r=r['results'] if isinstance(r,dict) else r
   assert next(x['count'] for x in r[1]['rows'] if x['definition']=='Fastener')==count
   assert not r[2]['errors'] and not r[2]['conflicts']
   collision=r[3];assert collision['count']==0 and collision['pairs_not_checked']==0 and not collision['truncated'] and not collision['budget_exceeded']
   model=json.loads(run([a.cli,'eval',str(design)]));pusher=next(b for b in model['bodies'] if b['name']=='PusherBlock')
   center=[(x+y)/2 for x,y in zip(pusher['bbox']['min'],pusher['bbox']['max'])]
   cases.append({'remaining':count,'pusher_bbox_center_mm':center,'nails':count,'interference_count':collision['count'],'unchecked_pairs':collision['pairs_not_checked'],'reopen':'pass'})
 for case in cases[1:]:
  travel=4*(80-case['remaining']);delta=[case['pusher_bbox_center_mm'][i]-cases[0]['pusher_bbox_center_mm'][i] for i in range(3)]
  assert math.isclose(delta[0],travel*math.cos(math.radians(25)),abs_tol=1e-5),delta
  assert math.isclose(delta[2],travel*math.sin(math.radians(25)),abs_tol=1e-5),delta
  case['pusher_travel_vector_mm']=delta
 if a.design.read_bytes()!=source:raise RuntimeError('source design changed during verification')
 result={'status':'pass','source_sha256':hashlib.sha256(source).hexdigest(),'cases':cases,'scope':'Regenerated nominal geometry at three static states. Zero-nail state requires the agent bridge suppression transition and is not covered here; spring force, engagement, physical feeding, stop logic, structural and safety performance are unverified.'}
 a.output.write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result))
if __name__=='__main__':main()
