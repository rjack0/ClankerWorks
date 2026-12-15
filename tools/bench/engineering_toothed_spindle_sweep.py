#!/usr/bin/env python3
"""Sample native assembly interference as the geared spindle rotates."""
import argparse,json,subprocess,tempfile
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--design',required=True);p.add_argument('--output',required=True,type=Path);a=p.parse_args()
with tempfile.TemporaryDirectory(prefix='spindle-sweep-') as d:
 d=Path(d);c=[]
 for deg in range(0,31,2):c += [{'command':'joint.drive','params':{'joint':'SpindleJoint','value':deg}},{'command':'inspect.interference','params':{'budget_s':10,'skip_within':'occurrence'}}]
 request=d/'request.json';result=d/'result.json';request.write_text(json.dumps({'commands':c}))
 proc=subprocess.run([a.cli,'run',str(request),'--in',a.design,'--results','--json-out',str(result)],capture_output=True,text=True,timeout=180)
 if proc.returncode:raise RuntimeError(proc.stderr[-5000:])
 raw=json.loads(result.read_text());raw=raw['results'] if isinstance(raw,dict) else raw;rows=[]
 for i in range(0,len(raw),2):
  drive,check=raw[i:i+2];rows.append({'angle_deg':i,'interferences':check['count'],'unchecked':check['pairs_not_checked'],'budget_exceeded':check['budget_exceeded'],'truncated':check['truncated'],'reached':len(drive.get('values',[]))==1 and abs(drive['values'][0]['value']-i)<1e-7 and not drive.get('errors') and not drive.get('conflicts') and not drive.get('stopped_by_contact') and not drive.get('stopped_by_loop')})
 status='pass' if len(rows)==16 and all(r['reached'] and r['interferences']==0 and r['unchecked']==0 and not r['budget_exceeded'] and not r['truncated'] for r in rows) else 'fail_or_unknown'
 out={'status':status,'samples':rows,'scope':'16 static interference samples, not continuous gear contact, backlash, fatigue, force or performance verification'}
 a.output.write_text(json.dumps(out,indent=2)+'\n');print(json.dumps(out))
