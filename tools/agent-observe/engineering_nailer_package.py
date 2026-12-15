"""Build revision-linked candidate manufacturing work from native nailer observations."""
from nailer_package import ROUTES

def worklist(snapshot):
 rows=snapshot['bom'];out=[]
 for row in rows:
  name=row['component'];route=ROUTES.get(name)
  operations,checks=route if route is not None else ([],[])
  item={'component':name,'quantity':row['quantity'],'candidate_operations':operations,'inspection_characteristics':checks,
        'route_status':'not_verified' if route else 'unknown','material':'unknown','tolerance':'unknown','machine_capability':'unknown'}
  dims=snapshot['manufacturing_requirements']
  if name=='Cylinder':item['minimum_blank_length_mm']=dims['cylinder_length_mm']
  if name=='Driver':item['minimum_blank_length_mm']=dims['driver_blank_minimum_length_mm']
  if name=='Magazine':item['candidate_channel_height_mm']=dims['magazine_channel_height_mm']
  if name=='Fastener':item['specified_length_mm']=dims['fastener_length_mm']
  out.append(item)
 return {'status':'candidate','components':out,'unresolved':['materials','stock allowances','tolerances','tool access','process capability','inspection uncertainty'],
         'scope':'candidate worklist from declared fixture dimensions; not validated manufacturing or a released drawing'}
