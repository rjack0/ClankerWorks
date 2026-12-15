#!/usr/bin/env python3
"""Generate a parameterized independent native nail-feed mechanism concept.

Common local frame: X toward feed exit; Z nail axis; Y magazine width.
This is an isolated, straight feed concept, not integrated into the angled full nailer.
"""
import argparse,json,subprocess,time
from pathlib import Path

def cmd(command,**params):return {'command':command,'params':params}
def main():
 p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--out-dir',required=True,type=Path);a=p.parse_args()
 out=a.out_dir;out.mkdir(parents=True,exist_ok=False);c=[]
 for n,v in [('nail_L','50.8 mm'),('nail_pitch','4 mm'),('nail_capacity','80'),('nail_remaining','80'),('rail_len','nail_pitch * (nail_capacity - 1) + 20 mm'),('rail_h','nail_L + 12 mm'),('pusher_front','-5.7 mm - nail_pitch * (nail_remaining - 1)'),('pusher_x','pusher_front - 8 mm'),('ribbon_L','pusher_x + rail_len')]:
  c.append(cmd('parameters.add',name=n,expression=v,**({'unit':''} if n in ('nail_capacity','nail_remaining') else {})))
 def box(name,l,w,h,x,y,z,op='new',targets=None):
  d=dict(length=l,width=w,height=h,corner=[x,y,z],operation=op)
  if targets:d['targets']=targets
  else:d['body_name']=name
  c.append(cmd('solid.box',**d))
 box('Magazine','rail_len',18,'rail_h','-rail_len',-9,0)
 box(None,'rail_len - 4 mm',14,'rail_h - 4 mm','-rail_len + 2 mm',-7,2,'cut',['Magazine'])
 # Side slot accepts a pusher arm and remains bounded by end stops.
 box(None,'rail_len - 4 mm',3,1.5,'-rail_len + 2 mm',6.8,7,'cut',['Magazine'])
 box('Pusher',8,13.6,10,'pusher_x',-6.8,2.2)
 box(None,3,3.6,1,'pusher_x + 2 mm',6.7,7.2,'join',['Pusher'])
 # Conceptual thin constant-force spring ribbon; coil is a bounding drum, not a wound strip.
 box('SpringRibbon','ribbon_L',0.5,1,'-rail_len + 2 mm',9.8,7.2)
 box('CoilCase',4,3,6,'-rail_len - 2 mm',9,4.7)
 c += [cmd('solid.cylinder',radius=1.5,height='nail_L',base=[-4,0,2.2],operation='new',body_name='Fastener')]
 for names,color in [(['Magazine'],'#343b46'),(['Pusher'],'#deae36'),(['SpringRibbon','CoilCase'],'#b8c4ce'),(['Fastener'],'#dedede')]:c.append(cmd('appearance.assign',bodies=names,color=color))
 for n,b in [('Magazine','Magazine'),('Pusher','Pusher'),('SpringRibbon','SpringRibbon'),('CoilCase','CoilCase'),('Fastener','Fastener')]:
  c += [cmd('component.create',name=n,parent='root',activate=False,grounded=n=='Magazine'),cmd('component.move_bodies',bodies=[b],component=n)]
 c.append(cmd('occurrence.ground',occurrence='Magazine:1',grounded=True))
 c.append(cmd('solid.pattern.rectangular',name='FastenerStrip',components=['Fastener'],dir1=[-1,0,0],count1='nail_remaining',spacing1='nail_pitch'))
 c += [cmd('joint.as_built',type='slider',name='FeedTravel',a='Magazine',b='Pusher',at={'occurrence':'Magazine','point':[0,0,0],'z':[1,0,0]}),
       cmd('joint.limits',joint='FeedTravel',min='0 mm',max='nail_pitch * (nail_capacity - 1)'),
       cmd('joint.list'),cmd('assembly.bom'),cmd('occurrence.properties',occurrence='Pusher:1'),cmd('occurrence.properties',occurrence='SpringRibbon:1')]
 script=out/'commands.json';script.write_text(json.dumps({'commands':c},indent=2))
 t=time.perf_counter();r=subprocess.run([a.cli,'run',str(script),'--save',str(out/'feed_80.sc'),'--results','--json-out',str(out/'build_results.json')],capture_output=True,text=True,timeout=180)
 (out/'stderr.log').write_text(r.stderr);(out/'stdout.log').write_text(r.stdout)
 if r.returncode:raise RuntimeError(r.stderr+'\n'+r.stdout)
 print(json.dumps({'status':'built','seconds':time.perf_counter()-t,'model':str(out/'feed_80.sc')}))
if __name__=='__main__':main()
