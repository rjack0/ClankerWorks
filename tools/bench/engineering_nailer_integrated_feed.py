#!/usr/bin/env python3
"""Build an illustrative editable pneumatic nailer; dimensions are assumptions, not a product design."""
import argparse,json,math,subprocess,time
from pathlib import Path

def cmd(command,**params): return {'command':command,'params':params}
def main():
 p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--out-dir',type=Path,required=True);a=p.parse_args()
 a.out_dir.mkdir(parents=True,exist_ok=False);out=a.out_dir.resolve(); commands=[]
 for name,expr in [('nail_L','50.8 mm'),('stroke_margin','8 mm'),('stroke','nail_L + stroke_margin'),('bore','40 mm'),('radial_clear','0.2 mm'),('piston_rest','stroke + 10 mm'),('cyl_h','stroke + 28 mm'),('nail_pitch','4 mm'),('nail_count','80'),('nail_remaining','nail_count'),('rail_len','nail_pitch * (nail_count - 1) + 20 mm'),('rail_h','nail_L + 12 mm')]: commands.append(cmd('parameters.add',name=name,expression=expr,**({'unit':''} if name in ('nail_count','nail_remaining') else {})))
 def cylinder(name,r,h,z=0,x=0,y=0):commands.append(cmd('solid.cylinder',radius=r,height=h,base=[x,y,z],operation='new',body_name=name))
 def box(name,l,w,h,x,y,z):commands.append(cmd('solid.box',length=l,width=w,height=h,corner=[x,y,z],operation='new',body_name=name))
 def cut_cylinder(name,r,h,z=0,x=0,y=0):commands.append(cmd('solid.cylinder',radius=r,height=h,base=[x,y,z],operation='cut',targets=[name]))
 cylinder('HousingShell',30,'cyl_h + 6 mm',0);cut_cylinder('HousingShell',23.2,'cyl_h + 8 mm',-1)
 cylinder('CylinderLiner',23,'cyl_h',0);cut_cylinder('CylinderLiner','bore/2','cyl_h + 2 mm',-1)
 cylinder('PistonHead','bore/2 - radial_clear',8,'piston_rest')
 box('DriverBlade',8,3,'piston_rest + 30 mm',-4,-1.5,-30)
 box('NoseGuide',20,14,35,-10,-7,-35);commands.append(cmd('solid.box',length=9,width=4,height=37,corner=[-4.5,-2,-36],operation='cut',targets=['NoseGuide']))
 box('MagazineRail','rail_len',20,'rail_h','-rail_len - 15 mm',-10,-80);commands.append(cmd('solid.box',length='rail_len - 4 mm',width=16,height='rail_h - 4 mm',corner=['-rail_len - 13 mm',-8,-78],operation='cut',targets=['MagazineRail']))
 # Open the delivery end in the driver's plane instead of letting the driver
 # penetrate the rail end wall during its travel.
 commands.append(cmd('solid.box',length=12,width=5,height='rail_h + 2 mm',corner=[-26,-2.5,-81],operation='cut',targets=['MagazineRail']))
 # Place the pusher behind the last patterned fastener and the spring envelope
 # alongside the rail.  These are concept envelopes, not a validated feed design.
 box('PusherBlock',8,15,20,'-31.7 mm - nail_pitch * (nail_remaining - 1)',-7.5,-75)
 cylinder('FeedSpringEnvelope',4,70,-65,-35,14)
 box('TriggerBlade',8,6,25,20,-3,-35)
 box('ContactSafety',5,4,20,-16,10.1,-45)
 # Rise with the magazine's nail-length-dependent top, and share a real
 # 28 x 1 mm planar face with the grip leg (rather than an edge-only joint).
 box('GripHandle',70,24,24,-100,-12,'nail_L - 45.8 mm')
 box('GripLeg',28,12,95,-100,11,'nail_L - 140.8 mm')
 box('TriggerGuard',36,8,40,12,-4,-40);commands.append(cmd('solid.box',length=26,width=10,height=30,corner=[17,-5,-35],operation='cut',targets=['TriggerGuard']))
 cylinder('ValveCap',29,6,'cyl_h + 6 mm')
 cylinder('Fastener',1.5,'nail_L',-70,-22,0)
 for bodies,color in [(['HousingShell','GripHandle','GripLeg'],'#ca2f25'),(['CylinderLiner','PistonHead','DriverBlade','ValveCap'],'#aeb7c0'),(['NoseGuide','MagazineRail','PusherBlock','TriggerGuard'],'#303943'),(['TriggerBlade','ContactSafety'],'#efb940'),(['FeedSpringEnvelope','Fastener'],'#d8dde0')]:
  commands.append(cmd('appearance.assign',bodies=bodies,color=color))
 for name,body,ground in [('Housing','HousingShell',True),('Cylinder','CylinderLiner',False),('Piston','PistonHead',False),('Driver','DriverBlade',False),('Nose','NoseGuide',False),('Magazine','MagazineRail',False),('Pusher','PusherBlock',False),('FeedSpring','FeedSpringEnvelope',False),('Trigger','TriggerBlade',False),('ContactSafety','ContactSafety',False),('Grip','GripHandle',False),('GripLeg','GripLeg',False),('TriggerGuard','TriggerGuard',False),('Cap','ValveCap',False),('Fastener','Fastener',False)]:
  commands += [cmd('component.create',name=name,parent='root',activate=False,grounded=ground),cmd('component.move_bodies',bodies=[body],component=name)]
 commands.append(cmd('occurrence.ground',occurrence='Housing:1',grounded=True))
 for name in ('Magazine','Pusher','FeedSpring','Fastener'):
  commands.append(cmd('occurrence.move',occurrence=f'{name}:1',axis=[0,1,0],angle='-25 deg',origin=[-15,0,-40]))
 commands.append(cmd('component.capture_position'))
 commands.append(cmd('solid.pattern.rectangular',name='FastenerStrip',components=['Fastener'],dir1=[-math.cos(math.radians(25)),0,-math.sin(math.radians(25))],count1='nail_remaining',spacing1='nail_pitch'))
 for name,b in [('CylinderSeat','Cylinder'),('NoseSeat','Nose'),('MagazineSeat','Magazine'),('SpringSeat','FeedSpring'),('CapSeat','Cap'),('NailReference','Fastener'),('GripSeat','Grip'),('GripLegSeat','GripLeg'),('TriggerGuardSeat','TriggerGuard')]:
  commands.append(cmd('joint.as_built',type='rigid',name=name,a='Housing',b=b,at={'occurrence':'Housing','point':[0,0,0],'z':[0,0,1]}))
 commands += [cmd('joint.as_built',type='slider',name='PistonTravel',a='Housing',b='Piston',at={'occurrence':'Housing','point':[0,0,0],'z':[0,0,1]}),
              cmd('joint.as_built',type='rigid',name='DriverSeat',a='Piston',b='Driver',at={'occurrence':'Piston','point':[0,0,0],'z':[0,0,1]}),
              cmd('joint.as_built',type='slider',name='FeedTravel',a='Magazine',b='Pusher',at={'occurrence':'Magazine','point':[0,0,0],'z':[1,0,0]}),
              cmd('joint.as_built',type='revolute',name='TriggerPivot',a='Housing',b='Trigger',at={'occurrence':'Housing','point':[20,0,-10],'z':[0,1,0]}),
              cmd('joint.as_built',type='slider',name='SafetyTravel',a='Housing',b='ContactSafety',at={'occurrence':'Housing','point':[0,0,0],'z':[0,0,1]}),
              cmd('joint.limits',joint='PistonTravel',min='-stroke',max='0 mm'),cmd('joint.list'),cmd('assembly.bom')]
 script=out/'nailer_build.json';script.write_text(json.dumps({'commands':commands},indent=2)+'\n')
 result=out/'nailer_build_results.json';model=out/'nailer_50_8.sc';start=time.perf_counter()
 run=subprocess.run([a.cli,'run',str(script),'--save',str(model),'--results','--timings','--json-out',str(result)],capture_output=True,text=True,timeout=180)
 (out/'build_stdout.log').write_text(run.stdout);(out/'build_stderr.log').write_text(run.stderr)
 if run.returncode:raise RuntimeError(f'build exited {run.returncode}, inspect {out}')
 print(json.dumps({'status':'built','path':str(model),'commands':len(commands),'elapsed_ms':(time.perf_counter()-start)*1000,'scope':'conceptual nominal envelopes; no physical or safety verification'}))
if __name__=='__main__':main()
