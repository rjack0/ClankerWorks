"""Count-driven update of the explicitly supported integrated nailer fixture."""
import math

class InvalidFeed(ValueError):pass

def _call(bridge,command,params=None):
 return bridge.call('execute',{'command':command,'params':params or {}})

def snapshot(bridge):
 commands=[{'command':'parameters.list'},{'command':'assembly.bom'},{'command':'joint.list'}, {'command':'occurrence.properties','params':{'occurrence':'Pusher:1'}}] + [{'command':'timeline.inspect','params':{'feature':x}} for x in ('Cylinder8','BodyTransfer15','FastenerStrip')]
 packet=bridge.call('batch',{'commands':commands,'rollback':False})
 if packet.get('ok') is not True or packet.get('completed')!=7 or len(packet.get('results',[]))!=7:raise InvalidFeed('incomplete native feed snapshot')
 params,bom,joints,pusher,cylinder,transfer,pattern=packet['results'];vals={}
 for name,unit in [('nail_remaining',''),('nail_count',''),('nail_pitch','mm'),('nail_L','mm')]:
  found=[x for x in params['parameters'] if x.get('name')==name]
  if len(found)!=1 or found[0].get('unit')!=unit or found[0].get('error'):raise InvalidFeed('missing or invalid feed parameter '+name)
  value=found[0].get('value')
  if type(value) not in (float,int) or not math.isfinite(value):raise InvalidFeed('non-finite feed parameter '+name)
  vals[name]=value
 if not (vals['nail_remaining'].is_integer() if isinstance(vals['nail_remaining'],float) else True):raise InvalidFeed('remaining nails must be integer')
 if not 0<=vals['nail_remaining']<=vals['nail_count'] or vals['nail_pitch']<=0:raise InvalidFeed('remaining nails exceed supported capacity')
 rows=[x for x in bom.get('rows',[]) if x.get('definition')=='Fastener']
 if (vals['nail_remaining']==0 and rows) or (vals['nail_remaining']>0 and (len(rows)!=1 or rows[0].get('count')!=vals['nail_remaining'])):raise InvalidFeed('native BOM disagrees with nail count')
 if cylinder.get('definition',{}).get('body_names')!=['Fastener'] or transfer.get('definition',{}).get('bodies')!=['Fastener'] or pattern.get('definition',{}).get('pattern',{}).get('count1')!='nail_remaining':raise InvalidFeed('unexpected fastener feature definitions')
 if any(x.get('suppressed')!=(vals['nail_remaining']==0) for x in (cylinder,transfer,pattern)):raise InvalidFeed('fastener feature suppression disagrees with count')
 if joints.get('errors') or joints.get('conflicts') or joints.get('floating'):raise InvalidFeed('assembly joints report problems')
 bodies=[x for x in pusher.get('bodies',[]) if x.get('name')=='PusherBlock']
 if len(bodies)!=1 or bodies[0].get('closed') is not True:raise InvalidFeed('pusher geometry missing')
 bounds=bodies[0]['bbox'];center=[(bounds['min'][i]+bounds['max'][i])/2 for i in range(3)]
 if not all(math.isfinite(x) for x in center):raise InvalidFeed('invalid pusher bounds')
 return {'parameters':vals,'fastener_quantity':rows[0]['count'] if rows else 0,'pusher_center_mm':center}

def change(bridge,document,revision,count,tool_error):
 if type(count)!=int or count<0:raise ValueError('remaining count must be a nonnegative integer')
 before=snapshot(bridge);old=before['parameters']
 if count>old['nail_count']:raise ValueError('remaining count exceeds capacity')
 identity=_call(bridge,'document.revision')
 if identity.get('document_id')!=document or identity.get('revision')!=revision:raise RuntimeError('document changed during feed inspection')
 checkpoint=_call(bridge,'edit.checkpoint').get('checkpoint')
 if type(checkpoint)!=int or checkpoint<1:raise RuntimeError('checkpoint was not confirmed')
 try:
  features=['Cylinder8','BodyTransfer15','FastenerStrip']
  if count==0 and old['nail_remaining']>0:
   _call(bridge,'timeline.suppress',{'features':features,'suppressed':True})
  _call(bridge,'parameters.change',{'name':'nail_remaining','expression':str(count)})
  if count==0 and old['nail_remaining']>0:_call(bridge,'occurrence.bom_type',{'occurrence':'Fastener:1','bom_type':'reference'})
  if count>0 and old['nail_remaining']==0:
   _call(bridge,'timeline.suppress',{'features':features,'suppressed':False})
   _call(bridge,'occurrence.bom_type',{'occurrence':'Fastener:1','bom_type':'normal'})
  after=snapshot(bridge);new=after['parameters']
  if new['nail_remaining']!=count or new['nail_count']!=old['nail_count'] or new['nail_pitch']!=old['nail_pitch'] or new['nail_L']!=old['nail_L']:raise InvalidFeed('feed parameter propagation mismatch')
  travel=(old['nail_remaining']-count)*old['nail_pitch'];d=[after['pusher_center_mm'][i]-before['pusher_center_mm'][i] for i in range(3)]
  expected=[travel*math.cos(math.radians(25)),0,travel*math.sin(math.radians(25))]
  if any(not math.isclose(x,y,rel_tol=0,abs_tol=1e-5) for x,y in zip(d,expected)):raise InvalidFeed('pusher did not follow strip count and pitch')
  final=_call(bridge,'document.revision')
  if final.get('document_id')!=document:raise RuntimeError('document identity changed')
 except (InvalidFeed,tool_error) as error:
  try:
   if _call(bridge,'document.revision').get('document_id')!=document:raise RuntimeError('document identity changed')
   restored=_call(bridge,'edit.restore_checkpoint',{'checkpoint':checkpoint});end=_call(bridge,'document.revision')
   if restored.get('restored') is not True or end.get('document_id')!=document:raise RuntimeError('restore unconfirmed')
   return {'status':'rolled_back','document':document,'base_revision':revision,'result_revision':end['revision'],'reason':str(error)}
  except (tool_error,RuntimeError,OSError) as e:return {'status':'restore_failed','document':document,'reason':str(error),'restore_error':str(e),'retry':'inspect before retry'}
 try:_call(bridge,'edit.restore_checkpoint',{'checkpoint':checkpoint,'forget':True});cleanup='forgotten'
 except (tool_error,RuntimeError,OSError):cleanup='unknown'
 return {'status':'committed','document':document,'base_revision':revision,'result_revision':final['revision'],'before':before,'after':after,'pusher_travel_mm':d,'checkpoint_cleanup':cleanup,'scope':'parametric geometric fixture; physical feeding, spring force and safety are unverified; multi-call transaction is not concurrency-safe'}
