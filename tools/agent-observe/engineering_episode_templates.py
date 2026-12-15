"""Persistent bounded native modeling templates; no arbitrary code execution."""
import json,math,re
import engineering_program as ep
KEY='org.solidcraft.agent.episodes'
COMMANDS={'parameters.add','parameters.change','solid.box','solid.cylinder','solid.shell','gear.edit'}
CHECKS={'body_count','feature_count','body_volume','body_bounds','cylinder_axis','cylinder_clear','component_cylinder_axis'}
class TemplateError(ValueError):pass

def name_ok(name):
 if not isinstance(name,str) or not re.fullmatch(r'[A-Za-z][A-Za-z0-9_.-]{0,63}',name):raise TemplateError('invalid template name')

def instantiate(template,overrides):
 if not isinstance(template,dict) or set(template)!={'version','inputs','commands','requirements'} or template['version']!=1:raise TemplateError('invalid versioned template')
 inputs=template['inputs']
 if not isinstance(inputs,dict) or not 1<=len(inputs)<=32:raise TemplateError('template needs 1 to 32 inputs')
 if not isinstance(overrides,dict) or set(overrides)-set(inputs):raise TemplateError('unknown input override')
 quantities={}
 for key,spec in inputs.items():
  name_ok(key)
  if not isinstance(spec,dict) or set(spec)!={'unit','default','min','max'} or spec['unit'] not in ('mm','in','1'):raise TemplateError('invalid input specification')
  dim,minimum=ep._quantity({'value':spec['min'],'unit':spec['unit']});_,maximum=ep._quantity({'value':spec['max'],'unit':spec['unit']})
  if minimum>maximum:raise TemplateError('invalid input bounds')
  q=overrides.get(key,{'value':spec['default'],'unit':spec['unit']});actual,value=ep._quantity(q)
  if actual!=dim or not minimum<=value<=maximum:raise TemplateError('input outside bounds or dimension '+key)
  quantities[key]={'value':value,'unit':'mm' if dim=='length' else '1'}
 def resolve(node,depth=0):
  if depth>32:raise TemplateError('template nesting too deep')
  if isinstance(node,list):return [resolve(x,depth+1) for x in node]
  if isinstance(node,dict):
   if set(node)=={'input'}:
    if node['input'] not in quantities:raise TemplateError('unknown input reference')
    return ep._quantity(quantities[node['input']])[1]
   if set(node)=={'expr'}:
    dim,value=ep._expr(node['expr'],quantities)
    if dim not in ('length','scalar'):raise TemplateError('unsupported expression dimension')
    return value
   return {k:resolve(v,depth+1) for k,v in node.items()}
  if node is None or type(node) in (str,int,float,bool):
   if type(node)==float and not math.isfinite(node):raise TemplateError('nonfinite value')
   return node
  raise TemplateError('unsupported template value')
 commands=template['commands'];requirements=template['requirements']
 if not isinstance(commands,list) or not 1<=len(commands)<=128 or not isinstance(requirements,list) or not 1<=len(requirements)<=32:raise TemplateError('invalid episode size')
 if any(not isinstance(x,dict) or set(x)!={'command','params'} or x['command'] not in COMMANDS or not isinstance(x['params'],dict) for x in commands):raise TemplateError('unadmitted template command')
 if any(not isinstance(x,dict) or x.get('kind') not in CHECKS for x in requirements):raise TemplateError('unadmitted template requirement')
 return {'commands':resolve(commands),'requirements':resolve(requirements),'inputs':quantities}

def call(b,command,params=None):return b.call('execute',{'command':command,'params':params or {}})
def identity(b):
 r=call(b,'document.revision')
 if not isinstance(r.get('document_id'),str) or type(r.get('revision'))!=int:raise TemplateError('invalid document identity')
 return r

def registry(b):
 data=call(b,'document.metadata').get('metadata',{}).get(KEY,{'version':1,'templates':{}})
 if not isinstance(data,dict) or set(data)!={'version','templates'} or data['version']!=1 or not isinstance(data['templates'],dict) or len(data['templates'])>64:raise TemplateError('invalid template registry')
 return data

def store(b,name,template):
 name_ok(name);base=identity(b);compiled=instantiate(template,{})
 data=registry(b);templates=dict(data['templates']);templates[name]=template
 if len(templates)>64:raise TemplateError('too many templates')
 data={'version':1,'templates':templates}
 try:encoded=json.dumps(data,allow_nan=False,separators=(',',':'))
 except (ValueError,TypeError) as e:raise TemplateError('invalid template JSON') from e
 if len(encoded.encode())>131072:raise TemplateError('template registry too large')
 if identity(b)!=base:raise TemplateError('document changed during template preparation')
 result=call(b,'document.metadata.set',{'key':KEY,'value':data})
 if result.get('metadata',{}).get(KEY)!=data:raise RuntimeError('template storage unconfirmed')
 end=identity(b)
 if end['document_id']!=base['document_id']:raise RuntimeError('document identity changed')
 return {'status':'stored','name':name,'document':base['document_id'],'base_revision':base['revision'],'result_revision':end['revision'],'command_count':len(compiled['commands']),'scope':'definition only; not executed'}

def execute(b,name,inputs,tool_error):
 name_ok(name);base=identity(b);data=registry(b)
 if name not in data['templates']:raise TemplateError('template not found')
 compiled=instantiate(data['templates'][name],inputs)
 if identity(b)!=base:raise TemplateError('document changed during template preparation')
 request={'document':base['document_id'],'revision':base['revision'],'commands':compiled['commands'],'requirements':compiled['requirements']}
 try:r=b.call('engineering_episode',request)
 except tool_error as error:
  if isinstance(error.result,dict) and error.result.get('status') in ('refused','rolled_back','restore_failed'):r=error.result
  else:raise
 if not isinstance(r,dict):raise RuntimeError('invalid episode receipt')
 return {'name':name,'inputs':compiled['inputs'],'receipt':r,'scope':'native episode with declared checks; no implied physical or manufacturing verification'}
