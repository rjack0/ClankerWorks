"""Conditional quasi-static spring/drag screen for the integrated nailer fixture.

All loads, spring constants and force limits are caller-supplied scenarios, not
measurements. This does not prove contact, motion, buckling, feed reliability or safety.
"""
import math

FIELDS={'preload_n','rate_n_per_mm','fixed_drag_n','drag_per_nail_n','safety_factor','max_force_n'}

def validate(spec):
 if not isinstance(spec,dict) or set(spec)!=FIELDS:raise ValueError('feed screen requires exactly '+', '.join(sorted(FIELDS)))
 for key,value in spec.items():
  if type(value) not in (int,float) or not math.isfinite(value) or value<0:raise ValueError(key+' must be finite and nonnegative')
 if spec['safety_factor']<1 or spec['max_force_n']<=0:raise ValueError('safety_factor must be >=1 and max_force_n positive')

def screen(snapshot,spec):
 validate(spec)
 params=snapshot['parameters'];capacity=params['nail_count'];count=params['nail_remaining'];pitch=params['nail_pitch']
 if type(capacity) not in (int,float) or not math.isfinite(capacity) or int(capacity)!=capacity or not 1<=capacity<=10000:raise ValueError('unsupported capacity')
 if type(count) not in (int,float) or not math.isfinite(count) or int(count)!=count or not 0<=count<=capacity:raise ValueError('invalid remaining count')
 if type(pitch) not in (int,float) or not math.isfinite(pitch) or pitch<=0:raise ValueError('invalid pitch')
 capacity=int(capacity);count=int(count)
 def row(n):
  extension=(n-1)*pitch
  force=spec['preload_n']+spec['rate_n_per_mm']*extension
  drag=spec['fixed_drag_n']+n*spec['drag_per_nail_n']
  required=spec['safety_factor']*drag
  if not all(math.isfinite(v) for v in (extension,force,drag,required)):raise ValueError('scenario arithmetic overflow')
  reserve=force-required
  return {'remaining':n,'spring_extension_mm':extension,'spring_force_n':force,'estimated_drag_n':drag,'required_force_n':required,'force_reserve_n':reserve,'drive_pass':reserve>=0,'force_limit_pass':force<=spec['max_force_n']}
 rows=[row(n) for n in range(1,capacity+1)]
 weakest=min(rows,key=lambda r:r['force_reserve_n']);strongest=max(rows,key=lambda r:r['spring_force_n'])
 if capacity>1 and not math.isfinite((rows[-1]['spring_force_n']/2+rows[-2]['spring_force_n']/2)*(pitch/1000)):raise ValueError('scenario energy overflow')
 if count:
  current=rows[count-1]
  if count>1:
   next_force=rows[count-2]['spring_force_n'];current={**current,'ideal_spring_work_to_next_nail_j':(current['spring_force_n']/2+next_force/2)*(pitch/1000)}
  else:current={**current,'ideal_spring_work_to_next_nail_j':None}
 else:current=None
 return {'status':'conditional_pass' if weakest['drive_pass'] and strongest['force_limit_pass'] else 'fail',
         'current':current,'worst_drive':weakest,'maximum_spring_force':strongest,'states_checked':capacity,
         'inputs':dict(spec),'model':'linear spring, extension=(remaining-1)*pitch, drag=fixed+remaining*per_nail',
         'limits':'hypothetical quasi-static screen; no spring selection, geometry, contact, variation, dynamic feed, empty-state energy, impact or physical validation'}
