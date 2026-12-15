"""Repeated warm native 72-edge extrusion including model volume verification."""
import argparse,hashlib,json,math,statistics,sys,time
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'agent-observe'))
from engineering_intent_bridge import Bridge
def main():
 p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--runs',type=int,default=30);a=p.parse_args()
 if not 2<=a.runs<=100:p.error('runs must be 2..100')
 cli=Path(a.cli);sha=hashlib.sha256(cli.read_bytes()).hexdigest()
 n=72;radius=50.;height=5.;points=[[radius*math.cos(2*math.pi*i/n),radius*math.sin(2*math.pi*i/n)] for i in range(n)];points.append(points[0])
 expected=n/2*radius**2*math.sin(2*math.pi/n)*height;b=Bridge(str(cli),None,None,None);samples=[]
 def execute(cmd,params):return b.call('execute',{'command':cmd,'params':params})
 try:
  for _ in range(a.runs):
   execute('file.new',{});start=time.perf_counter();execute('sketch.create',{'plane':'XY'});lines=execute('sketch.polygon.inscribed',{'center':[0,0],'radius':radius,'sides':n,'angle':0});execute('sketch.finish',{});execute('solid.extrude',{'distance':height});measure=execute('inspect.measure',{});elapsed=(time.perf_counter()-start)*1000
   assert len(lines['curves'])==n and math.isclose(measure['total']['volume_mm3'],expected,rel_tol=1e-8,abs_tol=0.0001),measure
   samples.append(elapsed)
 finally:b.close()
 values=sorted(samples);p95=values[math.ceil(.95*len(values))-1]
 print(json.dumps({'status':'pass','runs':len(samples),'median_ms':statistics.median(samples),'p95_nearest_rank_ms':p95,'max_ms':max(samples),'samples_ms':samples,'cli_sha256':sha,'expected_volume_mm3':expected,'limits':'one warm process, file.new excluded; regular polygon adds 144 constraints; volume check only; not full B02 gate'}))
if __name__=='__main__':main()
