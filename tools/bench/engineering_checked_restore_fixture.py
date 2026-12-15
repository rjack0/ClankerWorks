"""Force a reported post-mutation batch error and check native checkpoint restoration."""
import argparse,json,os,sys
from pathlib import Path
sys.path.insert(0,os.environ.get('SOLIDCRAFT_AGENT_DIR',str(Path(__file__).resolve().parents[1]/'agent-observe')))
from engineering_intent_bridge import Bridge,ToolError
def main():
 p=argparse.ArgumentParser();p.add_argument('--cli',required=True);a=p.parse_args();b=Bridge(a.cli,None,None,None)
 try:
  b.call('execute',{'command':'solid.box','params':{'length':2,'width':3,'height':4,'body_name':'Original'}})
  before=b.act({'action':'inspect'});rev=b.call('execute',{'command':'document.revision'});original=b.call
  def injected(tool,args):
   value=original(tool,args)
   if tool=='batch' and not args.get('dry_run'):raise ToolError({'error':'simulated reported failure after mutation'})
   return value
  b.call=injected
  result=b.act({'action':'apply_checked_batch','commands':[{'command':'solid.box','params':{'length':1,'width':1,'height':1,'corner':[10,0,0],'body_name':'Added'}}], 'expect':{'volume_mm3':25,'bodies':2}})
  b.call=original;after=b.act({'action':'inspect'});newrev=b.call('execute',{'command':'document.revision'})
  assert result['status']=='rolled_back' and before['bodies']==after['bodies'] and rev['document_id']==newrev['document_id'],(result,before,after)
  assert newrev['revision']!=rev['revision'],(rev,newrev)
  print(json.dumps({'status':'pass','injected_error':'after actual mutation','restore':'pass','original_body_preserved':True,'revision_changed_on_restore':True,'limits':'simulated reported error on live backend; lost transport and concurrent external writers not tested'}))
 finally:b.close()
if __name__=='__main__':main()
