import argparse,json,math,sys,time
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'agent-observe'))
from engineering_intent_bridge import Bridge,ToolError
def main():
 p=argparse.ArgumentParser();p.add_argument('--cli',required=True);a=p.parse_args();b=Bridge(a.cli,None,None,None)
 try:
  n=72;r=50;h=5;points=[[r*math.cos(2*math.pi*i/n),r*math.sin(2*math.pi*i/n)] for i in range(n)];points.append(points[0])
  volume=n/2*r*r*math.sin(2*math.pi/n)*h
  steps=[{'command':'sketch.create','params':{'plane':'XY'}},{'command':'sketch.line','params':{'points':points}},{'command':'sketch.finish','params':{}},{'command':'solid.extrude','params':{'distance':h}}]
  before=b.call('execute',{'command':'document.inspect','params':{}})
  start=time.perf_counter();wrapped=b.act({'action':'preview_batch','commands':steps,'expect':{'volume_mm3':volume,'tol':1e-8,'bodies':1}});result=wrapped['preview'];ms=(time.perf_counter()-start)*1000
  after=b.call('execute',{'command':'document.inspect','params':{}})
  assert result['rolled_back'] is True and result['expectation']['ok'] is True and before['bodies']==after['bodies']==[],result
  try:b.act({'action':'preview_batch','commands':steps,'expect':{'volume_mm3':volume*2,'tol':1e-8,'bodies':1}});raise AssertionError('wrong volume accepted')
  except ToolError as error: failure=error.result
  after_bad=b.call('execute',{'command':'document.inspect','params':{}});assert after_bad['bodies']==[],after_bad
  print(json.dumps({'status':'pass','elapsed_ms':ms,'steps':result.get('timings'),'correct_expectation':'pass','wrong_expectation_refused':True,'after_valid_and_invalid':'empty','failure':failure}))
 finally:b.close()
if __name__=='__main__':main()
