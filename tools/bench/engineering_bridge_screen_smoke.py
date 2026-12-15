#!/usr/bin/env python3
"""Verify batch screening through the real warm agent bridge and MCP backend."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import subprocess
import time


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--cli',required=True);p.add_argument('--bridge',required=True);p.add_argument('--design',required=True)
    a=p.parse_args()
    cmd=['python3',a.bridge,'--cli',a.cli,'--design',a.design,'--load-node','load','--diameter-parameter','shaft_od']
    process=subprocess.Popen(cmd,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,bufsize=1)
    def call(intent):
        start=time.perf_counter()
        process.stdin.write(json.dumps(intent)+'\n');process.stdin.flush()
        line=process.stdout.readline()
        if not line: raise RuntimeError(process.stderr.read())
        return json.loads(line),(time.perf_counter()-start)*1000
    try:
        baseline,_=call({'action':'verify'});assert baseline['ok'] and baseline['receipt']['status']=='pass',baseline
        revision=baseline['receipt']['revision']
        loads=[1.0+i*0.0003 for i in range(10000)]
        result,elapsed=call({'action':'screen_loads','values':loads,'unit':'kN'})
        assert result['ok'] and result['receipt']['status']=='screened',result
        receipt=result['receipt'];assert receipt['revision']==revision and receipt['accepted']==10000 and len(receipt['diameters_m'])==10000
        errors=[]
        for load,actual in zip(loads,receipt['diameters_m']):
            expected=(4.0*load*1000*0.07**3/(3*math.pi*210e9*0.000005))**0.25
            errors.append(abs(actual-expected));assert math.isclose(actual,expected,rel_tol=1e-11)
        ranged,range_ms=call({'action':'screen_range','start':1.0,'step':0.0003,'count':10000,'unit':'kN'})
        assert ranged['ok'] and ranged['receipt']['status']=='screened',ranged
        summary=ranged['receipt'];assert summary['count']==summary['accepted']==10000 and summary['rejected']==0
        assert summary['minimum']['index']==0 and summary['maximum']['index']==9999 and 'diameters_m' not in summary
        assert math.isclose(summary['minimum']['diameter_m'],receipt['diameters_m'][0],rel_tol=1e-11)
        assert math.isclose(summary['maximum']['diameter_m'],receipt['diameters_m'][-1],rel_tol=1e-11)
        invalid,_=call({'action':'screen_loads','values':[1],'unit':'lb'});assert not invalid['ok'],invalid
        final,_=call({'action':'verify'});assert final['ok'] and final['receipt']['revision']==revision and final['receipt']['status']=='pass',final
        print(json.dumps({'status':'pass','count':10000,'request_ms':elapsed,'range_summary_ms':range_ms,'max_absolute_error_m':max(errors),
            'document_revision':revision,'binary_sha256':hashlib.sha256(Path(a.cli).read_bytes()).hexdigest(),
            'limits':'one warm process; excludes input creation, model inference, speech, CAD candidates and physical verification'},indent=2))
    finally:
        process.stdin.close();process.wait(timeout=10)


if __name__=='__main__': main()
