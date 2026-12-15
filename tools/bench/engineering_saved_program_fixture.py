import argparse,json,sys,shutil,tempfile
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'agent-observe'))
from engineering_intent_bridge import Bridge
from engineering_program_store import StoreError
p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--design',required=True,type=Path);a=p.parse_args();src=a.design;cli=a.cli
ref=lambda x:{'ref':x};mm=lambda x:{'value':x,'unit':'mm'}
with tempfile.TemporaryDirectory(prefix='solidcraft-program-store-') as d:
 design=Path(d)/'nailer.sc';shutil.copyfile(src,design);b=Bridge(cli,str(design),None,None)
 try:
  rev=b.call('execute',{'command':'document.revision'})
  prog={'document':rev['document_id'],'revision':rev['revision'],'changes':[{'parameter':'nail_L','value':88.9,'unit':'mm'}],'assertions':{'version':1,'constraints':[{'id':'stroke','left':ref('stroke'),'right':{'op':'add','args':[ref('nail_L'),ref('stroke_margin')]},'tolerance':mm(1e-6)}]},'geometry':[{'kind':'body_bounds','feature_id':3,'body_name':'CylinderLiner','min_mm':[-23,-23,0],'max_mm':[23,23,{'expr':ref('cyl_h')}],'tolerance_mm':.001}]}
  stored=b.act({'action':'store_native_program','name':'nailer-length','program':prog});assert stored['status']=='stored';assert b.act({'action':'save'})['status']=='saved'
 finally:b.close()
 b=Bridge(cli,str(design),None,None)
 try:
  result=b.act({'action':'prepare_saved_native_program','name':'nailer-length','changes':[{'parameter':'nail_L','value':70,'unit':'mm'}]});assert result['status']=='prepared'
  assert abs(result['compiled']['requirements'][-1]['max_mm'][2]-106)<1e-6
  b.call('execute',{'command':'parameters.change','params':{'name':'stroke_margin','expression':'12 mm'}})
  rebound=b.act({'action':'prepare_saved_native_program','name':'nailer-length','changes':[{'parameter':'nail_L','value':70,'unit':'mm'}]})
  assert abs(rebound['compiled']['requirements'][-1]['max_mm'][2]-110)<1e-6
  try:b.act({'action':'prepare_saved_native_program','name':'nailer-length','changes':[{'parameter':'cyl_h','value':70,'unit':'mm'}]})
  except StoreError:pass
  else:raise AssertionError('unexpected target accepted')
  try:
   executed=b.act({'action':'execute_saved_native_program','name':'nailer-length'});assert executed['receipt']['status']=='committed',executed
  except ValueError as e:
   if 'does not advertise' not in str(e):raise
   executed={'status':'unsupported_backend_refused'}
  print(json.dumps({'stored':stored,'reopened_prepared':result,'after_direct_edit_prepared':rebound,'execution':executed},indent=2))
 finally:b.close()
