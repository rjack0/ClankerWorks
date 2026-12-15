#!/usr/bin/env python3
"""Sample one compiler process until it exits or the time limit expires."""
import argparse
import json
import subprocess
import time


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--pid',type=int,required=True)
    p.add_argument('--output',required=True)
    p.add_argument('--seconds',type=int,default=600)
    p.add_argument('--interval',type=float,default=5)
    a=p.parse_args()
    if a.pid<=0 or a.seconds<=0 or a.interval<=0: p.error('arguments must be positive')
    start=time.monotonic()
    with open(a.output,'x') as out:
        while time.monotonic()-start<a.seconds:
            proc=subprocess.run(['ps','-p',str(a.pid),'-o','etime=','-o','time=','-o','%cpu=','-o','rss=','-o','state=','-o','comm='],capture_output=True,text=True)
            if proc.returncode or not proc.stdout.strip():
                out.write(json.dumps({'elapsed_s':time.monotonic()-start,'status':'process_exited_or_unavailable'})+'\n');out.flush();break
            values=proc.stdout.strip().split(maxsplit=5)
            if len(values)!=6 or not values[5].endswith('/rustc'):
                out.write(json.dumps({'elapsed_s':time.monotonic()-start,'status':'identity_changed_or_unrecognized'})+'\n');out.flush();break
            etime,cpu_time,cpu,rss,state,command=values
            out.write(json.dumps({'elapsed_s':time.monotonic()-start,'pid':a.pid,'process_elapsed':etime,'cpu_time':cpu_time,'cpu_percent':float(cpu),'rss_kib':int(rss),'state':state,'command':command})+'\n');out.flush()
            time.sleep(a.interval)


if __name__=='__main__': main()
