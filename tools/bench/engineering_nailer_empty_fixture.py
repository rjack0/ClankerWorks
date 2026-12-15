import argparse,json,sys,shutil,tempfile
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'agent-observe') if Path(__file__).resolve().parents[1].name=='tools' else '/Users/rjack/Desktop/makertools/solidcraft/tools/agent-observe')
from engineering_intent_bridge import Bridge,parse_transcript
p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--design',required=True);a=p.parse_args()
tmp=tempfile.TemporaryDirectory(prefix='nailer-empty-');design=Path(tmp.name)/'test.sc';shutil.copyfile(a.design,design)
cli=a.cli; assert parse_transcript('set remaining nails to zero')['count']==0
b=Bridge(cli,str(design),None,None);results=[]
try:
 for count in (0,40,0):
  r=b.act({'action':'set_nailer_remaining','count':count});assert r['status']=='committed',r;assert r['after']['fastener_quantity']==count;results.append(r)
 length=b.act({'action':'set_nailer_length','value':88.9,'unit':'mm'});assert length['status']=='committed',length;results.append(length)
 assert b.act({'action':'save'})['status']=='saved'
finally:b.close()
b=Bridge(cli,str(design),None,None)
try:
 r=b.act({'action':'set_nailer_remaining','count':1});assert r['status']=='committed' and r['before']['fastener_quantity']==0 and r['after']['fastener_quantity']==1;results.append(r)
 original=b.call;reads=[0]
 def inject(tool,args):
  result=original(tool,args)
  if tool=='batch' and any(x.get('command')=='occurrence.properties' for x in args.get('commands',[])):
   reads[0]+=1
   if reads[0]==2:result['results'][3]['bodies'][0]['bbox']['max'][0]+=10
  return result
 b.call=inject;r=b.act({'action':'set_nailer_remaining','count':0});assert r['status']=='rolled_back',r;b.call=original
 p=b.call('execute',{'command':'parameters.list'})['parameters'];assert next(x['value'] for x in p if x['name']=='nail_remaining')==1
 results.append(r)
 print(json.dumps(results,indent=2))
finally:b.close()
