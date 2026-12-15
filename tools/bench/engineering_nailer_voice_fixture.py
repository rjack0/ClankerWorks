#!/usr/bin/env python3
"""Exercise an explicit synthetic voice instruction on a copied nailer design."""
import argparse,json,shutil,subprocess,tempfile,time
from pathlib import Path
def main():
 p=argparse.ArgumentParser()
 for n in ('python','session','bridge','model','cli','design'):p.add_argument('--'+n,required=True)
 a=p.parse_args()
 with tempfile.TemporaryDirectory(prefix='nailer-voice-',dir='/private/tmp') as folder:
  d=Path(folder);model=d/'nailer.sc';audio=d/'speech.aiff';shutil.copyfile(a.design,model)
  subprocess.run(['say','-v','Daniel','-o',str(audio),'Set the nail length to eighty eight point nine millimeters.'],check=True,capture_output=True,timeout=30)
  proc=subprocess.Popen([a.python,a.session,'--model',a.model,'--cli',a.cli,'--design',str(model)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
  try:
   ready=json.loads(proc.stdout.readline());assert ready['status']=='ready',ready
   proc.stdin.write(json.dumps({'audio':str(audio)})+'\n');proc.stdin.flush();out=json.loads(proc.stdout.readline())
   assert out['status']=='executed_and_saved' and out['interpreted']['action']=='set_nailer_length' and out['receipt']['status']=='committed',out
  finally:proc.stdin.close();proc.terminate();proc.wait(timeout=10)
  check=subprocess.run(['python3',a.bridge,'--cli',a.cli,'--design',str(model)],input='{"action":"inspect"}\n',text=True,capture_output=True,timeout=30,check=True)
  reopened=json.loads(check.stdout);assert reopened['ok'] and len(reopened['receipt']['bodies'])>=15,reopened
  print(json.dumps({'status':'pass','transcript':out['transcript'],'total_ms':out['total_ms'],'changed_length_mm':out['receipt']['after']['parameters_mm']['nail_L'],'reopened':'pass','scope':'synthetic audio file; not live microphone, general speech, or physical verification'}))
if __name__=='__main__':main()
