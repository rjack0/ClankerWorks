"""Apply a revisioned worker beam result through SolidCraft's atomic episode."""
import math

ROLE='P01/railportal.1/load_path'
PARAMS={'L':'P01_RailPortal_L','b':'P01_RailPortal_b','h':'P01_RailPortal_h','t':'P01_RailPortal_t'}
REQUIRED=('L>0','b>2*t','h>2*t','t>0')

def execute(bridge,state,document,revision,feature_id):
    if not isinstance(state,dict) or type(state.get('rev')) is not int or not isinstance(document,str) or not document or type(revision) is not int or revision<0 or type(feature_id) is not int or feature_id<=0:
        raise ValueError('valid worker state, document, revision and feature ID required')
    result=state.get('machine_synthesis_result')
    if not isinstance(result,dict) or result.get('revision')!=state['rev'] or result.get('release') is not False:
        raise ValueError('worker result missing or stale')
    parts=result.get('parts')
    if not isinstance(parts,list):raise ValueError('worker parts missing')
    roles=[p for p in parts if isinstance(p,dict) and p.get('part_role_id')==ROLE]
    if len(roles)!=1:raise ValueError('exactly one portal beam role required')
    role=roles[0]; checks=role.get('checks',[])
    if not isinstance(checks,list) or any(not any(isinstance(c,dict) and c.get('condition')==k and c.get('status')=='pass' for c in checks) for k in REQUIRED):
        raise ValueError('section dimensions unresolved or invalid')
    program=role.get('native_command_program');bindings=program.get('input_bindings') if isinstance(program,dict) else None
    if not isinstance(bindings,dict) or program.get('source_worker_revision')!=state['rev']:
        raise ValueError('native command program missing or stale')
    values={}; changes={}
    for key,param in PARAMS.items():
        b=bindings.get(key); inputs=state.get('inputs',{})
        if not isinstance(b,dict) or b.get('parameter')!=param or b.get('unit')!='m' or not isinstance(inputs,dict):raise ValueError('invalid beam binding '+key)
        source=inputs.get(b.get('input_id'))
        value=b.get('value')
        if not isinstance(source,dict) or source.get('unit')!='m' or source.get('value')!=value or source.get('source')!=b.get('source') or not isinstance(value,(int,float)) or isinstance(value,bool) or not math.isfinite(value) or value<=0:
            raise ValueError('stale or invalid beam input '+key)
        values[key]=value;changes[param]=format(value,'.15g')+' m'
    L,b,h,t=(values[k] for k in ('L','b','h','t'))
    if b<=2*t or h<=2*t:raise ValueError('invalid hollow section')
    volume=(b*h-(b-2*t)*(h-2*t))*L*1e9
    if not math.isfinite(volume) or volume<=0:raise ValueError('invalid beam volume')
    requirements=[{'kind':'body_volume','feature_id':feature_id,'body_name':'P01_RailPortal_Load_Path','equals_mm3':volume,'tolerance_mm3':max(0.1,volume*1e-10)}]
    requirements.append({'kind':'body_bounds','feature_id':feature_id,'body_name':'P01_RailPortal_Load_Path','min_mm':[0,0,0],'max_mm':[b*1000,h*1000,L*1000],'tolerance_mm':1e-5})
    return bridge.call('engineering_episode',{'document':document,'revision':revision,'commands':[{'command':'parameters.change','params':{'changes':changes}}],'requirements':requirements})
