"""Preview and commit a measured native 72-edge profile; reject a wrong expectation."""
import argparse,json,math,os,sys,tempfile
from pathlib import Path
sys.path.insert(0,os.environ.get('SOLIDCRAFT_AGENT_DIR',str(Path(__file__).resolve().parents[1]/'agent-observe')))
from engineering_intent_bridge import Bridge,ToolError
def main():
 p=argparse.ArgumentParser();p.add_argument('--cli',required=True);a=p.parse_args()
 n=72;r=50;h=5;points=[[r*math.cos(2*math.pi*i/n),r*math.sin(2*math.pi*i/n)] for i in range(n)];points.append(points[0]);volume=n/2*r*r*math.sin(2*math.pi/n)*h
 commands=[{'command':'sketch.create','params':{'plane':'XY'}},{'command':'sketch.line','params':{'points':points}},{'command':'sketch.finish','params':{}},{'command':'solid.extrude','params':{'distance':h}}]
 with tempfile.TemporaryDirectory(prefix='checked-profile-',dir='/private/tmp') as folder:
  path=str(Path(folder)/'profile.sc');b=Bridge(a.cli,None,None,None,[folder])
  try:
   try:b.act({'action':'apply_checked_batch','commands':commands,'expect':{'volume_mm3':2*volume,'bodies':1}});raise AssertionError('bad expected volume accepted')
   except ToolError:pass
   assert not b.act({'action':'inspect'})['bodies']
   r=b.act({'action':'apply_checked_batch','commands':commands,'expect':{'volume_mm3':volume,'tol':1e-8,'bodies':1}})
   assert r['status']=='committed' and r['preview']['rolled_back'] and r['commit']['expectation']['ok'],r
   assert len(b.act({'action':'inspect'})['bodies'])==1
   assert b.act({'action':'save_as','path':path})['status']=='saved'
  finally:b.close()
  b=Bridge(a.cli,path,None,None)
  try:
   m=b.call('execute',{'command':'inspect.measure','params':{}})
   assert math.isclose(m['total']['volume_mm3'],volume,rel_tol=1e-8)
   print(json.dumps({'status':'pass','wrong_expectation':'refused_before_commit','commit':'pass','save_reopen':'pass','volume_mm3':m['total']['volume_mm3'],'scope':'72 line sketch; volume and body count only'}))
  finally:b.close()
if __name__=='__main__':main()
