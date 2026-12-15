"""Change the explicit representative nailer fixture; not a physical design check."""
import math


class ValidationError(Exception): pass


def _run(bridge, command, params=None):
    return bridge.call('execute', {'command':command,'params':params or {}})


def _value(params,name):
    matches=[p for p in params if p.get('name')==name]
    if len(matches)!=1 or matches[0].get('error') or matches[0].get('unit')!='mm':
        raise ValidationError('missing or invalid fixture parameter '+name)
    v=matches[0].get('value')
    if type(v) not in (int,float) or not math.isfinite(v):raise ValidationError('non-finite fixture parameter '+name)
    return v


def _snapshot(bridge):
    pairs=[('Cylinder:1','CylinderLiner'),('Driver:1','DriverBlade'),('Magazine:1','MagazineRail'),('Fastener:1','Fastener'),('Piston:1','PistonHead')]
    commands=[{'command':'parameters.list','params':{}},{'command':'joint.list','params':{}}]
    commands += [{'command':'occurrence.properties','params':{'occurrence':occurrence}} for occurrence,_ in pairs]
    commands.append({'command':'assembly.bom','params':{}})
    packet=bridge.call('batch',{'commands':commands,'rollback':False})
    replies=packet.get('results')
    if packet.get('ok') is not True or packet.get('completed')!=len(commands) or not isinstance(replies,list) or len(replies)!=len(commands):
        raise ValidationError('incomplete nailer inspection batch')
    params=replies[0]['parameters']
    values={name:_value(params,name) for name in ('nail_L','stroke_margin','stroke','piston_rest','cyl_h','rail_h')}
    if not math.isclose(values['stroke'],values['nail_L']+values['stroke_margin'],abs_tol=1e-7):raise ValidationError('stroke dependency does not match declared fixture')
    if not math.isclose(values['cyl_h'],values['stroke']+28,abs_tol=1e-7):raise ValidationError('cylinder dependency does not match declared fixture')
    if not math.isclose(values['rail_h'],values['nail_L']+12,abs_tol=1e-7):raise ValidationError('magazine dependency does not match declared fixture')
    joints=replies[1]
    if joints.get('errors') or joints.get('conflicts') or joints.get('floating'):raise ValidationError('assembly joint errors, conflicts, or floating components')
    found=[j for j in joints.get('joints',[]) if j.get('name')=='PistonTravel' and j.get('type')=='slider']
    if len(found)!=1 or len(found[0].get('values',[]))!=1:raise ValidationError('fixture piston slider not found')
    limits=found[0]['values'][0].get('limits',[])
    if len(limits)!=2 or not all(type(x) in (int,float) for x in limits) or not math.isclose(limits[0],-values['stroke'],abs_tol=1e-6) or not math.isclose(limits[1],0,abs_tol=1e-6):
        raise ValidationError('piston limits do not match stroke')
    remaining_rows=[p for p in params if p.get('name')=='nail_remaining']
    empty=len(remaining_rows)==1 and remaining_rows[0].get('value')==0 and not remaining_rows[0].get('error')
    dims={}
    for (occurrence,body),obj in zip(pairs,replies[2:-1]):
        bodies=[b for b in obj.get('bodies',[]) if b.get('name')==body]
        if body=='Fastener' and empty and not bodies:continue
        if len(bodies)!=1 or bodies[0].get('closed') is not True:raise ValidationError('missing or open fixture body '+body)
        bounds=bodies[0]['bbox'];dims[body]=[bounds['max'][i]-bounds['min'][i] for i in range(3)]
        if any(not math.isfinite(v) or v<=0 for v in dims[body]):raise ValidationError('invalid measured body dimensions')
    if not math.isclose(dims['CylinderLiner'][2],values['cyl_h'],abs_tol=1e-5):raise ValidationError('cylinder length differs from parameter')
    if not math.isclose(dims['DriverBlade'][2],values['piston_rest']+30,abs_tol=1e-5):raise ValidationError('driver length differs from parameter')
    bom=replies[-1]
    rows=bom.get('rows')
    if not isinstance(rows,list):raise ValidationError('native assembly BOM missing')
    summary=[];names=set()
    for row in rows:
        name=row.get('definition');count=row.get('count')
        if not isinstance(name,str) or not name or name in names or type(count)!=int or count<1:raise ValidationError('invalid or duplicate native BOM row')
        names.add(name);summary.append({'component':name,'quantity':count,'material_status':'unknown'})
    if not ({'Cylinder','Piston','Driver','Magazine','Housing'} | (set() if empty else {'Fastener'}))<=names:raise ValidationError('nailer BOM lacks required components')
    return {'parameters_mm':values,'body_spans_mm':dims,'piston_limits_mm':limits,'joint_count':len(joints['joints']),
            'bom':summary,'manufacturing_requirements':{'status':'unknown','cylinder_length_mm':values['cyl_h'],
            'driver_blank_minimum_length_mm':values['piston_rest']+30,'magazine_channel_height_mm':values['rail_h'],
            'fastener_length_mm':values['nail_L'],'unresolved':['material','stock allowance','tolerances','process capability','inspection method']}}


def change_length(bridge,document,revision,value,unit,tool_error):
    if type(value) not in (int,float) or not math.isfinite(value) or unit not in ('mm','in'):
        raise ValueError('length requires a finite number and mm or in')
    length=float(value)*(25.4 if unit=='in' else 1)
    if not 50.8<=length<=88.9:raise ValueError('representative fixture supports 50.8 through 88.9 mm')
    before=_snapshot(bridge)
    pre=_run(bridge,'document.revision')
    if pre.get('document_id')!=document or pre.get('revision')!=revision:raise RuntimeError('document changed while checking fixture; inspect before retry')
    checkpoint=_run(bridge,'edit.checkpoint').get('checkpoint')
    if type(checkpoint)!=int or checkpoint<1:raise RuntimeError('invalid checkpoint; no change attempted')
    try:
        _run(bridge,'parameters.change',{'name':'nail_L','expression':format(length,'.15g')+' mm'})
        after=_snapshot(bridge)
        if not math.isclose(after['parameters_mm']['nail_L'],length,abs_tol=1e-6):raise ValidationError('nail length did not update')
        delta=length-before['parameters_mm']['nail_L']
        for name,factor in [('CylinderLiner',1),('DriverBlade',1),('MagazineRail',math.cos(math.radians(25)))]+([] if 'Fastener' not in before['body_spans_mm'] else [('Fastener',math.cos(math.radians(25)))]):
            actual=after['body_spans_mm'][name][2]-before['body_spans_mm'][name][2]
            if not math.isclose(actual,delta*factor,abs_tol=1e-5):raise ValidationError(name+' did not propagate as expected')
        if not math.isclose(after['body_spans_mm']['PistonHead'][0],before['body_spans_mm']['PistonHead'][0],abs_tol=1e-5):raise ValidationError('unrelated piston diameter changed')
        if after['bom']!=before['bom']:raise ValidationError('unrelated BOM quantities or components changed')
        end=_run(bridge,'document.revision')
        if end.get('document_id')!=document:raise RuntimeError('document identity changed; inspect before retry')
    except (ValidationError,tool_error) as error:
        try:
            now=_run(bridge,'document.revision')
            if now.get('document_id')!=document:raise RuntimeError('document identity changed')
            restored=_run(bridge,'edit.restore_checkpoint',{'checkpoint':checkpoint})
            final=_run(bridge,'document.revision')
            if restored.get('restored') is not True or final.get('document_id')!=document:raise RuntimeError('checkpoint restore not confirmed')
            return {'status':'rolled_back','document':document,'base_revision':revision,'result_revision':final['revision'],'reason':str(error)}
        except (tool_error,RuntimeError,OSError) as restore_error:
            return {'status':'restore_failed','document':document,'reason':str(error),'restore_error':str(restore_error),'retry':'inspect before retry'}
    try:_run(bridge,'edit.restore_checkpoint',{'checkpoint':checkpoint,'forget':True});cleanup='forgotten'
    except (tool_error,RuntimeError,OSError):cleanup='unknown'
    return {'status':'committed','document':document,'base_revision':revision,'result_revision':end['revision'],
            'before':before,'after':after,'checkpoint_cleanup':cleanup,
            'unresolved':['physical nail feed','safety interlock','pressure and impact','interference','material','manufacture'],
            'scope':'representative fixture geometry and slider limits; not a validated nailer'}
