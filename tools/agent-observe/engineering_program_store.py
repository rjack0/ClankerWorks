"""Store declarative program definitions in native document metadata.

Definitions are not verification results. Native execution revalidates against
current parameter values and requires a current document revision.
"""
import json
import re
import engineering_native_program as native

KEY='org.solidcraft.agent.programs'
class StoreError(ValueError):pass

def _name(name):
 if not isinstance(name,str) or not re.fullmatch(r'[A-Za-z][A-Za-z0-9_.-]{0,63}',name):raise StoreError('invalid program name')
 return name

def _call(bridge,command,params=None):return bridge.call('execute',{'command':command,'params':params or {}})

def _document(bridge):
 r=_call(bridge,'document.revision')
 if not isinstance(r.get('document_id'),str) or type(r.get('revision'))!=int:raise StoreError('invalid document identity')
 return r

def _load(bridge):
 meta=_call(bridge,'document.metadata').get('metadata')
 if not isinstance(meta,dict):raise StoreError('invalid document metadata')
 obj=meta.get(KEY,{'schema_version':1,'programs':{}})
 if not isinstance(obj,dict) or set(obj)!={'schema_version','programs'} or obj['schema_version']!=1 or not isinstance(obj['programs'],dict) or len(obj['programs'])>64:raise StoreError('invalid stored program registry')
 return obj

def _compile(bridge,request):
 params=_call(bridge,'parameters.list')
 if params.get('cycles') or not isinstance(params.get('parameters'),list):raise StoreError('invalid parameter state')
 return native.compile_program(request,params['parameters'])

def store(bridge,name,request):
 _name(name)
 if not isinstance(request,dict):raise StoreError('program must be an object')
 identity=_document(bridge)
 if request.get('document')!=identity['document_id'] or request.get('revision')!=identity['revision']:raise StoreError('document or revision mismatch')
 compiled=_compile(bridge,request)
 registry=_load(bridge)
 if _document(bridge)!=identity:raise StoreError('document changed while preparing program')
 body={k:request[k] for k in ('changes','assertions','geometry') if k in request}
 programs=dict(registry['programs']);programs[name]=body
 if len(programs)>64:raise StoreError('program registry full')
 registry={'schema_version':1,'programs':programs}
 try:encoded=json.dumps(registry,allow_nan=False,separators=(',',':'))
 except (ValueError,TypeError) as e:raise StoreError('program must contain finite JSON values') from e
 if len(encoded.encode())>131072:raise StoreError('program registry exceeds size limit')
 result=_call(bridge,'document.metadata.set',{'key':KEY,'value':registry})
 if result.get('metadata',{}).get(KEY)!=registry:raise RuntimeError('program storage was not confirmed')
 end=_document(bridge)
 if end['document_id']!=identity['document_id']:raise RuntimeError('document changed during program storage')
 return {'status':'stored','name':name,'document':identity['document_id'],'base_revision':identity['revision'],'result_revision':end['revision'],'compiled_requirements':len(compiled['requirements']),'scope':'stored definition; no execution or verification pass'}

def prepare(bridge,name,changes=None):
 _name(name);identity=_document(bridge);registry=_load(bridge);body=registry['programs'].get(name)
 if not isinstance(body,dict) or set(body) not in ({'changes','assertions'},{'changes','assertions','geometry'}):raise StoreError('unknown or invalid stored program')
 request={'document':identity['document_id'],'revision':identity['revision'],**body}
 if changes is not None:
  if not isinstance(changes,list) or not isinstance(body['changes'],list):raise StoreError('replacement changes must be a list')
  original=[x.get('parameter') for x in body['changes'] if isinstance(x,dict)]
  replacement=[x.get('parameter') for x in changes if isinstance(x,dict)]
  if len(original)!=len(body['changes']) or len(replacement)!=len(changes) or any(not isinstance(x,str) for x in original+replacement) or sorted(original)!=sorted(replacement):raise StoreError('replacement must target the same parameter names')
  request['changes']=changes
 compiled=_compile(bridge,request)
 if _document(bridge)!=identity:raise StoreError('document changed while preparing program')
 return {'status':'prepared','name':name,'document':identity['document_id'],'revision':identity['revision'],'program':request,'compiled':compiled,'scope':'revalidated definition; not executed'}
