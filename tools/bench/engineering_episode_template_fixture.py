import argparse,json,sys,tempfile
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'agent-observe'))
from engineering_intent_bridge import Bridge
from engineering_episode_templates import TemplateError
p=argparse.ArgumentParser();p.add_argument('--cli',required=True);a=p.parse_args();cli=a.cli
ref=lambda s:{'ref':s};half={'op':'divide','args':[ref('diameter'),{'value':2,'unit':'1'}]};neg={'op':'multiply','args':[{'value':-1,'unit':'1'},half]}
template={'version':1,'inputs':{'diameter':{'unit':'mm','default':20,'min':1,'max':100},'length':{'unit':'mm','default':100,'min':1,'max':300}},
 'commands':[{'command':'solid.cylinder','params':{'radius':{'expr':half},'height':{'input':'length'},'body_name':'Shaft'}}],
 'requirements':[{'kind':'body_count','equals':1},{'kind':'body_bounds','feature_id':1,'body_name':'Shaft','min_mm':[{'expr':neg},{'expr':neg},0],'max_mm':[{'expr':half},{'expr':half},{'input':'length'}],'tolerance_mm':.0001}]}
bad=json.loads(json.dumps(template));bad['requirements'][0]['equals']=3
with tempfile.TemporaryDirectory(prefix='solidcraft-template-') as td:
 path=Path(td)/'fixture.sc';b=Bridge(cli,None,None,None,allow_paths=[td])
 try:
  one=b.act({'action':'store_episode_template','name':'shaft','template':template});two=b.act({'action':'store_episode_template','name':'bad-shaft','template':bad})
  b.call('execute',{'command':'file.save_as','params':{'path':str(path)}})
 finally:b.close()
 b=Bridge(cli,str(path),None,None)
 try:
  success=b.act({'action':'execute_episode_template','name':'shaft','inputs':{'diameter':{'value':25,'unit':'mm'},'length':{'value':150,'unit':'mm'}}});assert success['receipt']['status']=='committed',success
  fails=b.act({'action':'execute_episode_template','name':'bad-shaft','inputs':{'diameter':{'value':25,'unit':'mm'},'length':{'value':150,'unit':'mm'}}});assert fails['receipt']['status']=='rolled_back',fails
  try:b.act({'action':'execute_episode_template','name':'shaft','inputs':{'diameter':{'value':200,'unit':'mm'}}})
  except (TemplateError,ValueError):pass
  else:raise AssertionError('out-of-range input accepted')
  b.act({'action':'save'});print(json.dumps({'stored':[one,two],'failed':fails,'success':success,'scope':'native shaft geometry; not a physical shaft design'},indent=2))
 finally:b.close()
 b=Bridge(cli,str(path),None,None)
 try:
  inspect=b.call('execute',{'command':'document.inspect'});assert len(inspect['bodies'])==1,inspect
 finally:b.close()
