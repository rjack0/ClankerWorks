"""Compile supported dimensional programs into one native engineering episode.

Only length parameters and assertions comparing a parameter to an expression
whose inputs are changed directly or unaffected by the changes are admitted.
"""
import math
import engineering_program as ep
import engineering_projection as projection

class NativeProgramError(ValueError):pass

def compile_program(request,parameters):
 if not isinstance(request,dict) or set(request) not in ({'document','revision','changes','assertions'},{'document','revision','changes','assertions','geometry'}):raise NativeProgramError('program requires document, revision, changes, assertions, and optional geometry checks')
 if not isinstance(request['document'],str) or not request['document'] or type(request['revision'])!=int or request['revision']<0:raise NativeProgramError('invalid document or revision')
 changes=request['changes'];assertions=request['assertions']
 if not isinstance(changes,list) or not 1<=len(changes)<=32:raise NativeProgramError('requires 1 to 32 changes')
 rows={}
 for p in parameters:
  name=p.get('name')
  if not isinstance(name,str) or name in rows:raise NativeProgramError('invalid or duplicate parameter')
  rows[name]=p
 inputs={}
 for name,row in rows.items():
  unit='1' if row.get('unit')=='' else row.get('unit')
  if unit in ep._UNITS and not row.get('error'):
   q={'value':row.get('value'),'unit':unit};ep._quantity(q);inputs[name]=q
 projected=dict(inputs);commands=[];changed=set()
 for item in changes:
  if not isinstance(item,dict) or set(item)!={'parameter','value','unit'}:raise NativeProgramError('invalid change')
  name=item['parameter']
  if not isinstance(name,str) or name in changed or name not in rows or rows[name].get('source')!='user' or rows[name].get('unit')!='mm':raise NativeProgramError('change requires unique existing user length parameter')
  dim,value=ep._quantity({'value':item['value'],'unit':item['unit']})
  if dim!='length':raise NativeProgramError('change must have length units')
  changed.add(name);projected[name]={'value':value,'unit':'mm'}
  commands.append({'command':'parameters.change','params':{'name':name,'expression':format(value,'.15g')+' mm'}})
 ep.evaluate(assertions,inputs)
 def refs(expr):
  if set(expr)=={'ref'}:return {expr['ref']}
  if set(expr)=={'value','unit'}:return set()
  if set(expr)=={'op','args'}:return refs(expr['args'][0])|refs(expr['args'][1])
  raise NativeProgramError('unsupported expression')
 def resolve_references(expression):
  for reference in refs(expression):
   try:projected[reference]=projection.project(reference,rows,projected,changed)
   except projection.ProjectionError as error:raise NativeProgramError(str(error)) from error
 checks=[{'kind':'parameter_length','name':item['parameter'],'equals_mm':ep._quantity({'value':item['value'],'unit':item['unit']})[1],'tolerance_mm':1e-7} for item in changes]
 geometry=request.get('geometry',[])
 if not isinstance(geometry,list):raise NativeProgramError('geometry checks must be a list')
 allowed={'body_count','feature_count','body_volume','body_bounds','cylinder_axis','cylinder_clear','component_cylinder_axis'}
 if any(not isinstance(g,dict) or g.get('kind') not in allowed for g in geometry):raise NativeProgramError('unsupported native geometry check')
 if len(checks)+len(assertions['constraints'])+len(geometry)>32:raise NativeProgramError('too many native checks')
 for item in assertions['constraints']:
  left,right=item['left'],item['right']
  if not isinstance(left,dict) or set(left)!={'ref'}:raise NativeProgramError('native assertion left side must be a parameter reference')
  name=left['ref']
  if name not in rows or rows[name].get('unit')!='mm':raise NativeProgramError('native assertion target must be a length parameter')
  resolve_references(right)
  dimension,expected=ep._expr(right,projected);tol_dimension,tolerance=ep._quantity(item['tolerance'])
  if dimension!='length' or tol_dimension!='length':raise NativeProgramError('native assertions require length units')
  checks.append({'kind':'parameter_length','name':name,'equals_mm':expected,'tolerance_mm':tolerance})
 length_fields={'min_mm','max_mm','center_xy_mm','z_mm','radius_mm','tolerance_mm'}
 def geometry_value(value,field):
  if isinstance(value,list):return [geometry_value(item,field) for item in value]
  if isinstance(value,dict) and set(value)=={'expr'}:
   if field not in length_fields:raise NativeProgramError('expressions are supported only in length-valued geometry fields')
   resolve_references(value['expr'])
   dimension,result=ep._expr(value['expr'],projected)
   if dimension!='length':raise NativeProgramError('geometry expression must have length units')
   return result
  if isinstance(value,dict):raise NativeProgramError('unsupported nested geometry value')
  return value
 for geometry_check in geometry:
  checks.append({key:geometry_value(value,key) for key,value in geometry_check.items()})
 return {'document':request['document'],'revision':request['revision'],'commands':commands,'requirements':checks}

def execute(bridge,request,tool_error):
 if not isinstance(request,dict) or not isinstance(request.get('document'),str):raise NativeProgramError('invalid program')
 catalog=bridge.request('tools/list',{})
 matches=[x for x in catalog.get('tools',[]) if x.get('name')=='engineering_episode']
 try:variants=matches[0]['inputSchema']['properties']['requirements']['items']['oneOf']
 except (IndexError,KeyError,TypeError):raise NativeProgramError('running backend does not advertise native parameter checks')
 if not any(v.get('properties',{}).get('kind',{}).get('const')=='parameter_length' for v in variants):raise NativeProgramError('running backend does not advertise native parameter checks')
 rev=bridge.call('execute',{'command':'document.revision','params':{}})
 if rev.get('document_id')!=request.get('document') or rev.get('revision')!=request.get('revision'):raise NativeProgramError('stale document revision')
 state=bridge.call('execute',{'command':'parameters.list','params':{}})
 if state.get('cycles') or not isinstance(state.get('parameters'),list):raise NativeProgramError('invalid parameter state')
 compiled=compile_program(request,state['parameters'])
 try:result=bridge.call('engineering_episode',compiled)
 except tool_error as error:
  if isinstance(error.result,dict) and error.result.get('status') in ('refused','rolled_back','restore_failed'):result=error.result
  else:raise
 if not isinstance(result,dict):raise RuntimeError('native episode returned an invalid receipt')
 return {'backend':'native_engineering_episode','compiled':compiled,'receipt':result,
         'scope':'one native episode with declared parameter and optional geometry checks; no physical or manufacturing verification'}
