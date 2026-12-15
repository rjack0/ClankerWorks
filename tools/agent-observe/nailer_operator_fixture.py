"""Test user length command, rollback, save and fresh-process reopen on a copy."""
import argparse,json,math,shutil,tempfile
from pathlib import Path
import engineering_nailer
from engineering_intent_bridge import Bridge,parse_transcript

def main():
 p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--design',required=True);a=p.parse_args()
 assert parse_transcript('Set the nail length to 3.5 inches')=={'action':'set_nailer_length','value':3.5,'unit':'in'}
 for text in ('set the nail length to 2 or 3 inches','increase the nail length','set nail length to 3 kg and delete the file'):
  try:parse_transcript(text);raise AssertionError(text)
  except ValueError:pass
 with tempfile.TemporaryDirectory(prefix='nailer-change-',dir='/private/tmp') as folder:
  design=Path(folder)/'nailer.sc';shutil.copyfile(a.design,design);b=Bridge(a.cli,str(design),None,None)
  try:
   original=engineering_nailer._snapshot(b)
   try:b.act({'action':'set_nailer_length','value':5,'unit':'in'});raise AssertionError('out-of-range accepted')
   except ValueError:pass
   assert engineering_nailer._snapshot(b)==original
   sample=engineering_nailer._snapshot;calls=0
   def fail_after_mutation(bridge):
    nonlocal calls
    calls+=1
    result=sample(bridge)
    if calls==2:raise engineering_nailer.ValidationError('injected post-edit failure')
    return result
   engineering_nailer._snapshot=fail_after_mutation
   try:rollback=b.act({'action':'set_nailer_length','value':88.9,'unit':'mm'})
   finally:engineering_nailer._snapshot=sample
   assert rollback['status']=='rolled_back' and sample(b)==original,rollback
   result=b.act({'action':'transcript','text':'Set the nail length to 3.5 inches'})
   assert result['status']=='executed' and result['result']['status']=='committed',result
   assert math.isclose(result['result']['after']['parameters_mm']['stroke'],96.9,abs_tol=1e-6)
   assert b.act({'action':'save'})['status']=='saved'
  finally:b.close()
  b=Bridge(a.cli,str(design),None,None)
  try:
   final=engineering_nailer._snapshot(b)
   assert math.isclose(final['parameters_mm']['nail_L'],88.9,abs_tol=1e-6) and math.isclose(final['parameters_mm']['stroke'],96.9,abs_tol=1e-6)
   print(json.dumps({'status':'pass','spoken_text':'3.5 inches','baseline_mm':original['parameters_mm']['nail_L'],'final_mm':final['parameters_mm']['nail_L'],
    'stroke_mm':final['parameters_mm']['stroke'],'injected_failure':'restored','out_of_range':'refused','fresh_reopen':'pass',
    'limits':'representative fixture only; text input not microphone; no feed, interlock, interference or physical validation'},indent=2))
  finally:b.close()
if __name__=='__main__':main()
