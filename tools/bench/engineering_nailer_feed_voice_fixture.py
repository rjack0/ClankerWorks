import argparse,json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'agent-observe'))
from engineering_intent_bridge import Bridge,parse_transcript
p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--design',required=True);a=p.parse_args()
assert parse_transcript('set the remaining nails to forty')=={'action':'set_nailer_remaining','count':40}
assert parse_transcript('set remaining nails to seventy-nine')=={'action':'set_nailer_remaining','count':79}
assert parse_transcript('set the remaining nails to 40')=={'action':'set_nailer_remaining','count':40}
assert parse_transcript('change nails remaining to one')=={'action':'set_nailer_remaining','count':1}
b=Bridge(a.cli,a.design,None,None)
try:
 out=[]
 for text in ('set the remaining nails to 40','change nails remaining to one'):
  x=b.act({'action':'transcript','text':text});assert x['status']=='executed' and x['result']['status']=='committed',x;out.append(x)
 for n in (-1,81):
  try:b.act({'action':'set_nailer_remaining','count':n})
  except ValueError:pass
  else:raise AssertionError('invalid count accepted')
 original=b.call; reads=[0]
 def inject(tool,args):
  result=original(tool,args)
  if tool=='batch' and any(x.get('command')=='occurrence.properties' for x in args.get('commands',[])):
   reads[0]+=1
   if reads[0]==2:result['results'][3]['bodies'][0]['bbox']['max'][0]+=10
  return result
 b.call=inject
 bad=b.act({'action':'set_nailer_remaining','count':2})
 assert bad['status']=='rolled_back',bad
 b.call=original
 params=b.call('execute',{'command':'parameters.list'})['parameters']
 assert next(x['value'] for x in params if x['name']=='nail_remaining')==1
 print(json.dumps({'success':out,'injected_failure':bad},indent=2))
finally:b.close()
