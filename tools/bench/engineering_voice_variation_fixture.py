#!/usr/bin/env python3
"""Test warm spoken shaft commands using generated audio and a copied design."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import shutil
import subprocess
import tempfile
import time


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for name in ('python','session','bridge','model','cli','design'):p.add_argument('--'+name,required=True)
    a=p.parse_args()
    with tempfile.TemporaryDirectory(prefix='solidcraft-voice-fixture-') as folder:
        folder=Path(folder);design=folder/'shaft.sc';shutil.copyfile(a.design,design)
        samples=[('Daniel',3,'Set the load on the shaft to 3 kilonewtons.'),('Karen',None,'Verify the shaft.'),('Tessa',2,'Set the shaft load to 2 kilonewtons.')]
        for voice,load,words in samples:
            subprocess.run(['say','-v',voice,'-o',str(folder/f'{voice}.aiff'),words],check=True,capture_output=True,timeout=30)
        cmd=[a.python,a.session,'--model',a.model,'--cli',a.cli,'--design',str(design),'--load-node','load','--diameter-parameter','shaft_od','--threads','2']
        start=time.perf_counter();process=subprocess.Popen(cmd,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,bufsize=1)
        ready=json.loads(process.stdout.readline());ready_ms=(time.perf_counter()-start)*1000;assert ready['status']=='ready',ready
        results=[]
        try:
            for voice,expected,_ in samples:
                process.stdin.write(json.dumps({'audio':str(folder/f'{voice}.aiff')})+'\n');process.stdin.flush()
                line=process.stdout.readline()
                if not line:raise RuntimeError(process.stderr.read())
                result=json.loads(line);results.append(result)
                if expected is None:
                    assert result['status']=='verification_result' and result['receipt']['status']=='pass',result
                else:
                    assert result['status']=='executed_and_saved' and result['interpreted']['value']==expected and result['interpreted']['unit']=='kN',result
        finally:process.stdin.close();process.wait(timeout=30)
        check=subprocess.run(['python3',a.bridge,'--cli',a.cli,'--design',str(design),'--load-node','load','--diameter-parameter','shaft_od'],
            input='{"action":"verify"}\n',capture_output=True,text=True,timeout=60)
        if check.returncode:raise RuntimeError(check.stderr)
        receipt=json.loads(check.stdout)['receipt'];assert receipt['status']=='pass',receipt
        shaft=next(c for c in receipt['checks'] if c['kind']=='body_bounds' and c['target']['body_name']=='Shaft')
        actual=shaft['actual_max_mm'][0]-shaft['actual_min_mm'][0]
        expected=(4*2000*0.07**3/(3*math.pi*210e9*0.000005))**0.25*1000
        assert math.isclose(actual,expected,abs_tol=0.0001),(actual,expected)
        print(json.dumps({'status':'pass','ready_ms':ready_ms,'commands':[{'voice':voice,'load_kN':load,'transcript':r['transcript'],'total_ms':r['total_ms']} for (voice,load,_),r in zip(samples,results)],
            'fresh_reopen_shaft_diameter_mm':actual,'model_sha256':hashlib.sha256(Path(a.model).read_bytes()).hexdigest(),
            'limits':'synthetic audio files; one shaft grammar; no live microphone, broad language understanding, physical validation or p95'},indent=2))


if __name__=='__main__':main()
