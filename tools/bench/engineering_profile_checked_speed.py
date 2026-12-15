"""Compare checked and restricted direct 72-edge creation in one warm process."""
import argparse,json,math,os,statistics,sys,time
from pathlib import Path
sys.path.insert(0,os.environ.get('SOLIDCRAFT_AGENT_DIR',str(Path(__file__).resolve().parents[1]/'agent-observe')))
from engineering_intent_bridge import Bridge
def main():
 p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--runs',type=int,default=12);a=p.parse_args()
 n=72;r=50.;h=5.;pts=[[r*math.cos(2*math.pi*i/n),r*math.sin(2*math.pi*i/n)] for i in range(n)];pts.append(pts[0]);vol=n/2*r*r*math.sin(2*math.pi/n)*h
 cmds=[{'command':'sketch.create','params':{'plane':'XY'}},{'command':'sketch.line','params':{'points':pts}},{'command':'sketch.finish','params':{}},{'command':'solid.extrude','params':{'distance':h,'operation':'new'}}];expect={'volume_mm3':vol,'tol':1e-8,'bodies':1}
 b=Bridge(a.cli,None,None,None);samples={'apply_checked_batch':[],'apply_profile_batch':[]}
 try:
  for i in range(a.runs):
   for action in (list(samples) if i%2==0 else list(reversed(samples))):
    b.call('execute',{'command':'file.new','params':{}});start=time.perf_counter();out=b.act({'action':action,'commands':cmds,'expect':expect});ms=(time.perf_counter()-start)*1000
    assert out['status']=='committed' and out['commit']['expectation']['ok'],out;samples[action].append(ms)
  b.call('execute',{'command':'file.new','params':{}})
  refused=b.act({'action':'apply_profile_batch','commands':cmds,'expect':{'volume_mm3':2*vol,'bodies':1}})
  assert refused['status']=='rolled_back' and not b.act({'action':'inspect'})['bodies'],refused
  summary={k:{'median_ms':statistics.median(v),'max_ms':max(v),'samples_ms':v} for k,v in samples.items()}
  print(json.dumps({'status':'pass','runs_each':a.runs,'summary':summary,'wrong_expectation':'restored','limits':'one warm process, new-document setup excluded, only supplied measurements checked'}))
 finally:b.close()
if __name__=='__main__':main()
