"""Small, declarative dimensional constraint evaluator (no CAD mutation)."""
import math

class ProgramError(ValueError): pass

_UNITS = {'mm': ('length', 1.0), 'in': ('length', 25.4), 'N': ('force', 1.0), 'kN': ('force', 1000.0), '1': ('scalar', 1.0)}

def _quantity(item):
    if not isinstance(item, dict) or set(item) != {'value','unit'} or item['unit'] not in _UNITS:
        raise ProgramError('quantity requires a supported unit and value')
    value=item['value']
    if type(value) not in (float,int) or not math.isfinite(value): raise ProgramError('quantity must be finite')
    dimension, factor=_UNITS[item['unit']]
    value=float(value)*factor
    if not math.isfinite(value): raise ProgramError('quantity conversion overflow')
    return dimension,value

def _expr(expr, inputs):
    if not isinstance(expr,dict): raise ProgramError('expression must be an object')
    if set(expr)=={'ref'}:
        key=expr['ref']
        if not isinstance(key,str) or key not in inputs: raise ProgramError('unknown reference: '+str(key))
        return _quantity(inputs[key])
    if set(expr)=={'value','unit'}: return _quantity(expr)
    if set(expr)=={'op','args'} and expr['op'] in ('add','subtract','multiply','divide') and isinstance(expr['args'],list) and len(expr['args'])==2:
        (dim,a),(other,b)=(_expr(arg,inputs) for arg in expr['args'])
        op=expr['op']
        if op in ('add','subtract'):
            if dim!=other: raise ProgramError('incompatible dimensions in expression')
            value=a+b if op=='add' else a-b
        elif op=='multiply':
            if dim!='scalar' and other!='scalar':raise ProgramError('multiplication requires a scalar operand')
            value=a*b;dim=other if dim=='scalar' else dim
        else:
            if other!='scalar' or b==0:raise ProgramError('division requires a nonzero scalar divisor')
            value=a/b
        if not math.isfinite(value): raise ProgramError('non-finite expression')
        return dim,value
    raise ProgramError('unsupported expression')

def evaluate(program, inputs):
    """Evaluate all constraints; values converted to mm/N; never executes code."""
    if not isinstance(program,dict) or set(program)!={'version','constraints'} or program['version']!=1 or not isinstance(program['constraints'],list) or not program['constraints']:
        raise ProgramError('expected version 1 program with constraints')
    if not isinstance(inputs,dict): raise ProgramError('inputs must be an object')
    results=[]; seen=set()
    for check in program['constraints']:
        if not isinstance(check,dict) or set(check)!={'id','left','right','tolerance'} or not isinstance(check['id'],str) or not check['id'] or check['id'] in seen:
            raise ProgramError('constraint requires a unique id, left, right and tolerance')
        seen.add(check['id'])
        dim,left=_expr(check['left'],inputs); other,right=_expr(check['right'],inputs); td,tol=_quantity(check['tolerance'])
        if dim!=other or dim!=td: raise ProgramError('constraint dimensions do not match')
        if tol<0: raise ProgramError('tolerance must be nonnegative')
        error=abs(left-right)
        if not math.isfinite(error): raise ProgramError('non-finite comparison')
        results.append({'id':check['id'],'pass':error<=tol,'dimension':dim,'error_base_units':error,'tolerance_base_units':tol})
    return {'status':'pass' if all(item['pass'] for item in results) else 'fail','constraints':results}


def execute(bridge, request, tool_error):
    """Change named existing length parameters and check a declarative program.

    Uses multiple tool calls, so this is not an atomic or concurrency-safe transaction.
    Lost transport outcomes are intentionally not retried or restored.
    """
    if not isinstance(request,dict) or set(request)!={'document','revision','changes','assertions'}:
        raise ProgramError('program requires document, revision, changes and assertions')
    document,revision=request['document'],request['revision']
    changes=request['changes']; assertions=request['assertions']
    if not isinstance(document,str) or not document or type(revision)!=int or revision<0:
        raise ProgramError('valid document and revision required')
    if not isinstance(changes,list) or not 1<=len(changes)<=32: raise ProgramError('requires 1 to 32 changes')
    if not isinstance(assertions,dict): raise ProgramError('assertions must be a program')
    parsed=[]; seen=set()
    for c in changes:
        if not isinstance(c,dict) or set(c)!={'parameter','value','unit'} or not isinstance(c['parameter'],str) or not c['parameter'] or c['parameter'] in seen:
            raise ProgramError('changes require unique parameter names, values and units')
        seen.add(c['parameter'])
        dimension,value=_quantity({'value':c['value'],'unit':c['unit']})
        if dimension!='length': raise ProgramError('only length parameter changes are supported')
        parsed.append((c['parameter'],value))
    def call(command,params=None):return bridge.call('execute',{'command':command,'params':params or {}})
    def identity():
        result=call('document.revision')
        if result.get('document_id')!=document:raise RuntimeError('document identity changed; inspect state')
        return result.get('revision')
    def snapshot():
        result=call('parameters.list')
        if not isinstance(result,dict) or not isinstance(result.get('parameters'),list) or result.get('cycles'):
            raise ProgramError('invalid or cyclic parameter state')
        inputs={};metadata={}
        for row in result['parameters']:
            name=row.get('name');unit=row.get('unit')
            if not isinstance(name,str) or name in metadata:raise ProgramError('invalid or duplicate parameter name')
            metadata[name]=row
            if unit in _UNITS and not row.get('error'):
                q={'value':row.get('value'),'unit':unit}
                _quantity(q);inputs[name]=q
        return inputs,metadata
    if identity()!=revision:raise ProgramError('stale document revision; no change attempted')
    before,metadata=snapshot()
    for name,_ in parsed:
        if name not in before or metadata[name].get('source')!='user' or _UNITS[before[name]['unit']][0]!='length':
            raise ProgramError('change must target an existing user length parameter: '+name)
    evaluate(assertions,before) # validate structure and dimensional references before mutation
    if identity()!=revision:raise ProgramError('document changed during inspection; no change attempted')
    checkpoint=call('edit.checkpoint').get('checkpoint')
    if type(checkpoint)!=int or checkpoint<1:raise RuntimeError('checkpoint not confirmed')
    try:
        for name,value in parsed:
            call('parameters.change',{'name':name,'expression':format(value,'.15g')+' mm'})
        after,_=snapshot()
        result=evaluate(assertions,after)
        for name,value in parsed:
            if name not in after or not math.isclose(_quantity(after[name])[1],value,rel_tol=0,abs_tol=1e-7):
                raise ProgramError('changed parameter did not match requested value: '+name)
        if result['status']!='pass':raise ProgramError('assertions failed: '+', '.join(x['id'] for x in result['constraints'] if not x['pass']))
        final=identity()
    except (ProgramError,tool_error) as error:
        try:
            identity()
            restored=call('edit.restore_checkpoint',{'checkpoint':checkpoint})
            final=identity()
            if restored.get('restored') is not True:raise RuntimeError('restore not confirmed')
            restored_inputs,_=snapshot()
            if restored_inputs!=before:raise RuntimeError('restored parameter snapshot differs')
            return {'status':'rolled_back','document':document,'base_revision':revision,'result_revision':final,'reason':str(error)}
        except (tool_error,ProgramError,RuntimeError,OSError) as restore_error:
            return {'status':'restore_failed','document':document,'reason':str(error),'restore_error':str(restore_error),'retry':'inspect before retry'}
    try:call('edit.restore_checkpoint',{'checkpoint':checkpoint,'forget':True});cleanup='forgotten'
    except (tool_error,RuntimeError,OSError):cleanup='unknown'
    return {'status':'committed','document':document,'base_revision':revision,'result_revision':final,
            'changes':[{'parameter':n,'before':before[n],'after':after[n]} for n,_ in parsed],
            'assertions':result,'checkpoint_cleanup':cleanup,
            'scope':'parameter assertions only; multi-call operation is not atomic against concurrent writers'}
