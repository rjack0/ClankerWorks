import argparse,json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'agent-observe'))
from engineering_intent_bridge import Bridge,ToolError
p=argparse.ArgumentParser();p.add_argument('--cli',required=True);p.add_argument('--design',required=True);a=p.parse_args();b=Bridge(a.cli,a.design,None,None)
try:
 id=b.call('execute',{'command':'document.revision'})
 commands=[{'command':'parameters.change','params':{'name':'shaft_od','expression':'22 mm'}},{'command':'gear.edit','params':{'component':'DriveGear','bore_diameter':22.2}}]
 checks=[{'kind':'body_bounds','feature_id':1,'body_name':'Shaft','min_mm':[-11,-11,0],'max_mm':[11,11,150],'tolerance_mm':.0001},{'kind':'component_cylinder_axis','component_id':20,'center_xy_mm':[0,0],'radius_mm':11.1,'z_mm':[0,10],'tolerance_mm':.0001}]
 out=b.call('engineering_episode',{'document':id['document_id'],'revision':id['revision'],'commands':commands,'requirements':checks})
 assert out['status']=='committed',out
 now=b.call('execute',{'command':'document.revision'})
 bad=[{'command':'parameters.change','params':{'name':'shaft_od','expression':'24 mm'}},{'command':'gear.edit','params':{'component':'DriveGear','bore_diameter':24.2}}]
 wrong=[{**checks[1],'radius_mm':99}]
 try:b.call('engineering_episode',{'document':id['document_id'],'revision':now['revision'],'commands':bad,'requirements':wrong})
 except ToolError as error:rolled=error.result
 else:raise AssertionError('bad gear expectation accepted')
 assert rolled['status']=='rolled_back',rolled
 params=b.call('execute',{'command':'parameters.list'})['parameters'];assert abs(next(x['value'] for x in params if x['name']=='shaft_od')-22)<1e-8
 now=b.call('execute',{'command':'document.revision'})
 verified=b.call('engineering_episode',{'document':id['document_id'],'revision':now['revision'],'commands':[commands[0]],'requirements':checks})
 assert verified['status']=='committed',verified
 print(json.dumps({'first':out,'wrong_gear_rollback':rolled,'post_rollback_recheck':verified},indent=2))
finally:b.close()
