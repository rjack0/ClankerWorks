#!/usr/bin/env python3
"""Cold CLI build+measure benchmark; fixtures are generated deterministically."""
import argparse, datetime, hashlib, json, math, os, platform, statistics, subprocess, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
DEFAULT = Path(os.environ.get('SOLIDCRAFT_CLI', str(REPO / 'target/debug/solidcraft-cli')))

def fixtures():
    box = lambda i: {'command':'solid.box','params':{'corner':[i*20,0,0], 'length':10+i*0.01, 'width':10, 'height':10, 'body_name':f'Part{i:03}', 'operation':'new_body'}}
    points = [[50*math.cos(2*math.pi*i/72),50*math.sin(2*math.pi*i/72)] for i in range(72)]
    return {'B01': [box(0)], 'B02': [
        {'command':'sketch.create','params':{'plane':'XY','name':'Profile'}},
        {'command':'sketch.line','params':{'points':points,'closed':True,'infer':False}},
        {'command':'sketch.finish','params':{}},
        {'command':'solid.extrude','params':{'sketch':'Profile','distance':10,'operation':'new','body_name':'Polygon'}}],
        'B03':[box(i) for i in range(100)]}

def check(name, output):
    bodies = output['bodies']; errors=[]
    expected_count = 100 if name == 'B03' else 1
    if len(bodies) != expected_count: errors.append(f'body count {len(bodies)} != {expected_count}')
    for i,b in enumerate(bodies):
        expected_volume = 0.5*72*50**2*math.sin(2*math.pi/72)*10 if name == 'B02' else (10+i*0.01)*100
        if not b.get('closed'): errors.append(f'body {i} not closed')
        v=b.get('volume_mm3')
        if v is None or not math.isclose(v,expected_volume,rel_tol=0.001,abs_tol=0.01): errors.append(f'body {i} volume {v} != {expected_volume}')
        target = ([-50,-50,0],[50,50,10]) if name == 'B02' else ([i*20,0,0],[i*20+10+i*0.01,10,10])
        for side,expected in zip(('min','max'),target):
            if any(abs(a-c)>0.01 for a,c in zip(b['bbox'][side],expected)): errors.append(f'body {i} bbox {side} {b["bbox"][side]} != {expected}')
    for t in output.get('timeline',[]):
        if t.get('error') or t.get('warning'): errors.append(f'timeline {t.get("name")}: {t.get("error")} {t.get("warning")}')
    return errors

def git(*args):
    try: return subprocess.check_output(['git','-C',str(REPO),*args],text=True,stderr=subprocess.DEVNULL).strip()
    except Exception: return None

def main():
    p=argparse.ArgumentParser(); p.add_argument('--cli',type=Path,default=DEFAULT); p.add_argument('--iterations',type=int,default=5); p.add_argument('--warmups',type=int,default=1); p.add_argument('--timeout',type=float,default=120); p.add_argument('--cases',nargs='+',choices=['B01','B02','B03'],default=['B01','B02','B03']); p.add_argument('--out',type=Path,required=True); a=p.parse_args()
    if a.iterations<1 or a.warmups<0: p.error('iterations must be positive and warmups nonnegative')
    result={'created_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'method':'Fresh subprocess: eval fixture with default each_feature validation, capture and parse JSON. Wall time includes startup, geometry, measurement and JSON serialization; excludes Python JSON parsing and correctness checks. Warmups are separate processes; OS and filesystem caches remain warm.', 'environment':{'platform':platform.platform(),'machine':platform.machine(),'processor':platform.processor(),'python':platform.python_version(),'cpu_count':os.cpu_count(),'cli':str(a.cli.resolve()),'cli_sha256':hashlib.sha256(a.cli.read_bytes()).hexdigest(),'repo_head_at_measurement':git('rev-parse','HEAD'),'repo_dirty_at_measurement':bool(git('status','--porcelain')),'binary_source_correspondence':'not established by hash; repository status is context only'},'iterations':a.iterations,'warmups':a.warmups,'timeout_seconds':a.timeout,'fixtures':{}}
    for name, commands in fixtures().items():
        if name not in a.cases: continue
        script=a.out.parent/f'{name}.json'; script.write_text(json.dumps({'commands':commands},indent=2)+'\n')
        samples=[]; failures=[]
        for i in range(a.warmups+a.iterations):
            start=time.perf_counter_ns()
            try:
                run=subprocess.run([str(a.cli),'eval',str(script)],capture_output=True,text=True,timeout=a.timeout)
                ms=(time.perf_counter_ns()-start)/1e6
                errs=([f'exit {run.returncode}: {run.stderr[-1000:]}'] if run.returncode else check(name,json.loads(run.stdout)))
            except Exception as exc:
                ms=(time.perf_counter_ns()-start)/1e6; errs=[f'{type(exc).__name__}: {exc}']
            row={'iteration':i-a.warmups,'wall_ms':ms,'validation_errors':errs}
            if i<a.warmups:
                if errs: failures.append({'warmup':i,'errors':errs})
            else:
                samples.append(row)
                if errs: failures.append({'iteration':i-a.warmups,'errors':errs})
            print(name, 'warmup' if i<a.warmups else 'sample',i,round(ms,2),'PASS' if not errs else str(errs)[:300],flush=True)
        values=sorted(x['wall_ms'] for x in samples if not x['validation_errors'])
        result['fixtures'][name]={'fixture_sha256':hashlib.sha256(script.read_bytes()).hexdigest(),'samples':samples,'failures':failures,'valid_samples':len(values),'p50_ms':statistics.median(values) if values else None,'p95_ms_nearest_rank':values[math.ceil(.95*len(values))-1] if values else None,'all_samples_valid':not failures and len(values)==a.iterations}
        a.out.write_text(json.dumps(result,indent=2)+'\n')
    return 0 if all(v['all_samples_valid'] for v in result['fixtures'].values()) else 1
if __name__=='__main__': raise SystemExit(main())
