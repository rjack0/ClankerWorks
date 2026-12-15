#!/usr/bin/env python3
"""Headless MCP smoke; illustrative envelopes and ideal physics, not design certification."""
import argparse, json, math, subprocess, tempfile, time, sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'agent-observe'))
from engineering_manufacturing import plan

def main():
 parser=argparse.ArgumentParser(description=__doc__)
 parser.add_argument('--cli',type=Path,required=True,help='Path to SolidCraft CLI')
 args=parser.parse_args()
 p=subprocess.Popen([str(args.cli),'mcp','--headless','--structured','--allow-path','/private/tmp'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,bufsize=1)
 seq=0
 def request(method,params):
  nonlocal seq
  seq+=1;p.stdin.write(json.dumps({'jsonrpc':'2.0','id':seq,'method':method,'params':params})+'\n');p.stdin.flush()
  while True:
   line=p.stdout.readline()
   if not line:raise RuntimeError('server ended: '+p.stderr.read())
   r=json.loads(line)
   if r.get('id')==seq:
    if 'error' in r:raise RuntimeError(r['error'])
    return r['result']
 def call(name,args,allow_error=False):
  t=time.perf_counter();r=request('tools/call',{'name':name,'arguments':args});elapsed=(time.perf_counter()-t)*1000
  if r.get('isError') and not allow_error:raise RuntimeError(str(r))
  return r.get('structuredContent',r),elapsed
 try:
  request('initialize',{'protocolVersion':'2025-03-26','capabilities':{},'clientInfo':{'name':'shaft-live','version':'1'}})
  p.stdin.write(json.dumps({'jsonrpc':'2.0','method':'notifications/initialized'})+'\n');p.stdin.flush()
  d=(4*2000*0.07**3/(3*math.pi*210e9*0.000005))**0.25*1000
  call('execute',{'command':'parameters.add','params':{'name':'shaft_od','expression':f'{d:.15f} mm'}})
  shaft,_=call('execute',{'command':'solid.cylinder','params':{'radius':'shaft_od/2','height':150,'body_name':'Shaft'}})
  fid=shaft['result']['feature']; env=[]
  for name,off,inner,z,height in [('BearingEnvelope',8,0.1,20,15),('RearBearingEnvelope',8,0.1,90,15),('HousingEnvelope',16,8.1,10,110),('GearEnvelope',20,0.1,125,20)]:
   value,_=call('execute',{'command':'solid.cylinder','params':{'radius':f'shaft_od/2 + {off} mm','height':height,'base':[0,0,z],'operation':'new','body_name':name}})
   call('execute',{'command':'solid.cylinder','params':{'radius':f'shaft_od/2 + {inner} mm','height':height+2,'base':[0,0,z-1],'operation':'cut','targets':[name]}})
   env.append({'feature_id':value['result']['feature'],'body_name':name,'radial_offset_mm':off,'z_offset_mm':z,'height_mm':height,'tolerance_mm':0.0001,'bore':{'inner_radial_offset_mm':inner,'volume_tolerance_mm3':0.0001}})
  plate,_=call('execute',{'command':'solid.box','params':{'length':100,'width':60,'height':6,'corner':[-50,-30,4],'operation':'new','body_name':'MountPlate'}})
  mount_fid=plate['result']['feature']
  for x,r in [(0,'shaft_od/2 + 8.1 mm'),(-40,3),(40,3)]:
   call('execute',{'command':'solid.cylinder','params':{'base':[x,0,3],'radius':r,'height':8,'operation':'cut','targets':['MountPlate']}})
  gear,_=call('execute',{'command':'gear.insert','params':{'name':'DriveGear','module':2,'teeth':30,'face_width':10,'bore_diameter':d+0.2,'flank_points':3}}); component=gear['result']['component']
  rev,_=call('execute',{'command':'document.revision'});doc=rev['result']['document_id'];revision=rev['result']['revision']
  inputs=[('load',2000,'newton'),('length',0.15,'metre'),('span',0.07,'metre'),('modulus',210e9,'pascal'),('limit',0.000005,'metre'),('ratio',0,'ratio')]
  nodes=[{'id':i,'operation':{'kind':'input','value':v,'unit':u}} for i,v,u in inputs]
  nodes += [{'id':'diameter','operation':{'kind':'supported_shaft_diameter','load':'load','length':'span','modulus':'modulus','deflection':'limit','bore_ratio':'ratio'}},{'id':'bore','operation':{'kind':'multiply_ratio','source':'diameter','ratio':'ratio'}}]
  binding={'diameter_node':'diameter','bore_node':'bore','bore_ratio_node':'ratio','length_node':'length','analysis_span_node':'span','feature_id':fid,'body_name':'Shaft','origin_mm':[0,0,0],'bounds_tolerance_mm':0.0001,'volume_tolerance_mm3':0.0001,'envelopes':env,'supports':{'first_feature_id':env[0]['feature_id'],'second_feature_id':env[1]['feature_id'],'load_z_offset_mm':62.5,'tolerance_mm':0.001},'bearing_life':{'kind':'ball','first_dynamic_rating_n':10000,'second_dynamic_rating_n':10000,'speed_rpm':1000,'required_life_hours':100},'torsion':{'torque_nm':1,'shear_modulus_pa':80e9,'allowable_shear_pa':100e6,'max_twist_rad':0.1},'gear':{'component_id':component,'radial_clearance_mm':0.1,'face_width_mm':10,'tolerance_mm':0.0001,'fit':{'shaft_lower_deviation_mm':-0.01,'shaft_upper_deviation_mm':0.0,'bore_lower_deviation_mm':0.0,'bore_upper_deviation_mm':0.01,'min_diametral_clearance_mm':0.19,'max_diametral_clearance_mm':0.23}}}
  binding['mounting']={'feature_id':mount_fid,'body_name':'MountPlate','corner_xy_mm':[-50,-30],'length_mm':100,'width_mm':60,'z_offset_mm':4,'thickness_mm':6,'clearance_offset_mm':8.1,'holes':[{'center_xy_mm':[-40,0],'radius_mm':3},{'center_xy_mm':[40,0],'radius_mm':3}],'tolerance_mm':0.0001,'volume_tolerance_mm3':0.0001}
  binding['strength']={'yield_strength_pa':250e6,'required_safety_factor':2.0,'torque_nm':1}
  record={'schema_version':1,'graph_revision':0,'nodes':nodes,'required_checks':['diameter'],'binding':binding,'verification_status':'not_run','reason':'fresh validation required'}
  overlap=json.loads(json.dumps(record));overlap['binding']['mounting']['holes'][0]['center_xy_mm']=[0,0]
  rejected_overlap,_=call('engineering_shaft',{'action':'initialize','document':doc,'revision':revision,'record':overlap,'commands':[{'command':'solid.box','params':{'length':1,'width':1,'height':1,'corner':[200,0,0]}}]},True)
  overlap_result=rejected_overlap.get('result')
  assert rejected_overlap.get('isError') is True or isinstance(overlap_result,str) or (isinstance(overlap_result,dict) and overlap_result.get('status')=='refused'),rejected_overlap
  after_overlap,_=call('execute',{'command':'document.revision'});assert after_overlap['result']['revision']==revision,after_overlap
  weak=json.loads(json.dumps(record));weak['binding']['strength']['yield_strength_pa']=1000
  refused_weak,_=call('engineering_shaft',{'action':'initialize','document':doc,'revision':revision,'record':weak,'commands':[{'command':'solid.box','params':{'length':1,'width':1,'height':1,'corner':[200,0,0]}}]},True)
  weak_result=refused_weak.get('result');assert refused_weak.get('isError') is True or isinstance(weak_result,str) or (isinstance(weak_result,dict) and weak_result.get('status')=='refused'),refused_weak
  weak_rev,_=call('execute',{'command':'document.revision'});assert weak_rev['result']['revision']==revision,weak_rev
  invalid=json.loads(json.dumps(record)); invalid['binding']['gear']['fit']['min_diametral_clearance_mm']=0.21
  refused,_=call('engineering_shaft',{'action':'initialize','document':doc,'revision':revision,'record':invalid,'commands':[{'command':'solid.box','params':{'length':1,'width':1,'height':1,'corner':[200,0,0]}}]},True)
  failure=refused.get('result');assert isinstance(failure,str) or (isinstance(failure,dict) and failure.get('status')=='refused'),refused
  unchanged,_=call('execute',{'command':'document.revision'});assert unchanged['result']['revision']==revision,unchanged
  init,init_ms=call('engineering_shaft',{'action':'initialize','document':doc,'revision':revision,'record':record,'commands':[{'command':'solid.box','params':{'length':1,'width':1,'height':1,'corner':[200,0,0]}}]});init=init['result'];assert init['status']=='committed',init
  mid=init['result_revision']
  before,_=call('engineering_shaft',{'action':'revalidate','document':doc,'revision':mid});before=before['result']
  spec={'material':'steel fixture assumption','stock_diameter_mm':27,'stock_length_mm':180,'radial_allowance_mm':1,'facing_allowance_mm':2,'grip_length_mm':20,'machine_max_diameter_mm':60,'machine_max_workpiece_length_mm':200,'od_tolerance_mm':0.1,'length_tolerance_mm':0.2,'bore_tolerance_mm':None,'inspection_uncertainty_mm':0.02,'turning_tooling':True,'boring_tooling':None,'workholding':True}
  pre_plan=plan(before,spec);assert pre_plan['status']=='conditional_pass',pre_plan
  change,change_ms=call('engineering_shaft',{'action':'change_load','document':doc,'revision':mid,'load_node':'load','load_newton':4000,'diameter_parameter':'shaft_od'});change=change['result'];assert change['status']=='committed',change
  failed,_=call('engineering_shaft',{'action':'change_load','document':doc,'revision':change['result_revision'],'load_node':'load','load_newton':16000,'diameter_parameter':'shaft_od'},True);assert failed.get('isError') is True or failed.get('result',{}).get('status')=='refused',failed
  stale,_=call('engineering_shaft',{'action':'change_load','document':doc,'revision':mid,'load_node':'load','load_newton':8000,'diameter_parameter':'shaft_od'},True);assert stale.get('isError') is True or stale.get('result',{}).get('status')=='refused',stale
  verified,verify_ms=call('engineering_shaft',{'action':'revalidate','document':doc,'revision':change['result_revision']});verified=verified['result'];assert verified['status']=='pass' and len(verified['checks'])==23 and all(c['passed'] for c in verified['checks']),verified
  post_plan=plan(verified,spec);assert post_plan['status']=='fail' and 'stock_diameter' in post_plan['failed'] and post_plan['revision']!=pre_plan['revision'],post_plan
  strength=verified['strength_screen'];assert strength['status']=='conditional_pass',strength
  actual_d=(4*4000*0.07**3/(3*math.pi*210e9*0.000005))**0.25
  expected_bending=32*(4000*0.07/4)/(math.pi*actual_d**3)
  assert math.isclose(strength['bending_stress_pa'],expected_bending,rel_tol=1e-10),strength
  fit=verified['gear_fit_screen']; assert fit['status']=='conditional_pass',fit
  assert math.isclose(fit['diametral_clearance_mm']['min'],0.2,abs_tol=1e-8)
  assert math.isclose(fit['diametral_clearance_mm']['max'],0.22,abs_tol=1e-8)
  axis=[c for c in verified['checks'] if c['kind']=='component_cylinder_axis']; assert len(axis)==1 and axis[0]['component_id']==component and axis[0]['passed'],axis
  call('execute',{'command':'solid.cylinder','params':{'base':[25,20,3],'radius':1,'height':8,'operation':'cut','targets':['MountPlate']}})
  damaged_rev,_=call('execute',{'command':'document.revision'});damaged_rev=damaged_rev['result']
  rejected,_=call('engineering_shaft',{'action':'change_load','document':doc,'revision':damaged_rev['revision'],'load_node':'load','load_newton':8000,'diameter_parameter':'shaft_od'},True)
  assert rejected.get('isError') is True or rejected.get('result',{}).get('status') in ('refused','rolled_back'),rejected
  unchanged,_=call('execute',{'command':'document.revision'});assert unchanged['result']['revision']==damaged_rev['revision'],unchanged
  call('execute',{'command':'edit.undo','params':{}})
  restored_rev,_=call('execute',{'command':'document.revision'});restored_rev=restored_rev['result']
  restored_mount,_=call('engineering_shaft',{'action':'revalidate','document':doc,'revision':restored_rev['revision']});assert restored_mount['result']['status']=='pass',restored_mount
  save_path=str(Path(tempfile.mkdtemp(prefix='solidcraft-gear-shaft-',dir='/private/tmp'))/'gear-shaft.sc')
  call('execute',{'command':'file.save_as','params':{'path':save_path}})
  p.stdin.close();p.terminate();p.wait(timeout=10)
  p=subprocess.Popen([str(args.cli),'mcp','--headless','--structured','--allow-path','/private/tmp'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,bufsize=1)
  request('initialize',{'protocolVersion':'2025-03-26','capabilities':{},'clientInfo':{'name':'gear-shaft-reopen','version':'1'}})
  p.stdin.write(json.dumps({'jsonrpc':'2.0','method':'notifications/initialized'})+'\n');p.stdin.flush()
  call('execute',{'command':'doc.open','params':{'path':save_path}})
  reopen_rev,_=call('execute',{'command':'document.revision'}); reopen_rev=reopen_rev['result']
  reopened,_=call('engineering_shaft',{'action':'revalidate','document':reopen_rev['document_id'],'revision':reopen_rev['revision']}); reopened=reopened['result']
  assert reopened['status']=='pass' and len(reopened['checks'])==23 and all(x['passed'] for x in reopened['checks']),reopened
  assert reopened['gear_fit_screen']['status']=='conditional_pass' and reopened['strength_screen']['status']=='conditional_pass',reopened
  for before,after in zip(verified['checks'],reopened['checks']):
   assert before['kind']==after['kind']
   for field in ('actual_mm3','actual_min_mm','actual_max_mm'):
    if field in before:
     a,b=before[field],after[field]
     if isinstance(a,list): assert len(a)==len(b) and all(math.isclose(x,y,rel_tol=1e-10,abs_tol=1e-7) for x,y in zip(a,b))
     else: assert math.isclose(a,b,rel_tol=1e-10,abs_tol=1e-7)
  call('execute',{'command':'gear.edit','params':{'component':component,'bore_offset':1}})
  displaced_rev,_=call('execute',{'command':'document.revision'});displaced_rev=displaced_rev['result']
  displaced,_=call('engineering_shaft',{'action':'revalidate','document':displaced_rev['document_id'],'revision':displaced_rev['revision']},True)
  assert displaced['result']['status'] in ('fail','unknown'),displaced
  assert any(c['kind']=='component_cylinder_axis' and not c['passed'] for c in displaced['result']['checks']),displaced
  call('execute',{'command':'edit.undo','params':{}})
  undo_rev,_=call('execute',{'command':'document.revision'});undo_rev=undo_rev['result']
  restored,_=call('engineering_shaft',{'action':'revalidate','document':undo_rev['document_id'],'revision':undo_rev['revision']});assert restored['result']['status']=='pass',restored
  out={'status':'pass','base_revision':revision,'final_revision':change['result_revision'],'checks':len(verified['checks']),'torsion':verified.get('torsion_screen'),'bearing_life':verified.get('bearing_life_screen'),'strength':verified.get('strength_screen'),'manufacturing_status':verified['manufacturing_requirements']['status'],'stock_plan_before':pre_plan,'stock_plan_after':post_plan,'initialize_ms':init_ms,'change_ms':change_ms,'revalidate_ms':verify_ms,'reopen':'pass','fit_screen':fit,'bad_fit_refused':'pass','offset_bore_rejected':'pass','undo_revalidation':'pass','saved_path':save_path,'limits':'Conditional beam and strength, idealized envelopes, inset clearance and declared factory inputs; no physical or manufacturing verification.'}
  print(json.dumps(out,indent=2))
 finally:
  p.stdin.close();p.terminate();p.wait(timeout=10)
if __name__=='__main__':main()
