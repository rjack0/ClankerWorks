"""Measure one bulk 72-edge sketch and extrusion through a warm MCP process."""
import argparse,json,math,sys,time
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'agent-observe'))
from engineering_intent_bridge import Bridge
def main():
 p=argparse.ArgumentParser();p.add_argument('--cli',required=True);a=p.parse_args()
 b=Bridge(a.cli,None,None,None)
 timings={}
 def call(command,params):
  t=time.perf_counter();result=b.call('execute',{'command':command,'params':params});timings[command]=(time.perf_counter()-t)*1000;return result
 try:
  n=72;r=50.;height=5.;points=[[r*math.cos(2*math.pi*i/n),r*math.sin(2*math.pi*i/n)] for i in range(n)];points.append(points[0])
  call('diagnostics.profile',{'reset':True,'enabled':True});start=time.perf_counter();call('sketch.create',{'plane':'XY'});lines=call('sketch.line',{'points':points});call('sketch.finish',{});call('solid.extrude',{'distance':height});measured=call('inspect.measure',{})
  elapsed=(time.perf_counter()-start)*1000;profile=call('diagnostics.profile',{'top':0,'enabled':False})
  expected=n/2*r*r*math.sin(2*math.pi/n)*height;actual=measured['total']['volume_mm3']
  assert len(lines['curves'])==n,(len(lines['curves']),lines)
  assert math.isclose(actual,expected,rel_tol=1e-8,abs_tol=0.0001),(actual,expected)
  print(json.dumps({'status':'pass','edges':n,'radius_mm':r,'height_mm':height,'expected_volume_mm3':expected,'actual_volume_mm3':actual,'elapsed_ms':elapsed,'stage_ms':timings,'profile':profile,'limits':'one warm process run; no p95, not a full B02 pass'}))
 finally:b.close()
if __name__=='__main__':main()
