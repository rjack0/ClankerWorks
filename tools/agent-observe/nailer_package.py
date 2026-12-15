#!/usr/bin/env python3
"""Derive a revision-bound conceptual manufacturing/inspection worklist from the native nailer BOM."""
import argparse,hashlib,json
from pathlib import Path

# Candidate routes are process hypotheses, not claims of actual material, capability,
# released tolerances, manufacturability, or part availability.
ROUTES={
 'Housing':(['cut stock or obtain near-net blank','bore cylinder seat','machine cap and attachment interfaces','deburr'],['cylinder bore diameter and axis','cap seating face','mounting positions']),
 'Cylinder':(['cut round stock','turn outer diameter','bore and finish internal cylinder','finish ends and ports'],['bore diameter and roundness','bore-to-outer-axis relation','length and surface finish']),
 'Piston':(['cut round stock','turn outside and end faces','machine rod/driver attachment','deburr'],['outside diameter','piston-to-cylinder clearance','attachment geometry']),
 'Driver':(['cut flat stock','mill or grind blade profile','machine piston attachment','finish functional faces'],['blade width and thickness','guide clearance','attachment position']),
 'Nose':(['prepare stock','mill guide channel','machine magazine and housing interfaces','deburr'],['driver channel width','fastener exit axis','mounting position']),
 'Magazine':(['cut stock or extrusion','machine channel and nose interface','form or machine pusher stops','deburr'],['channel width','feed length','nose alignment and mounting angle']),
 'Pusher':(['prepare stock','machine rail contact and spring interface','deburr'],['rail running clearance','travel limits','spring interface']),
 'FeedSpring':(['select or design spring','obtain material','form and heat treat if specified'],['free length','spring rate and preload','end geometry']),
 'Trigger':(['prepare stock','machine trigger profile and pivot','deburr'],['pivot diameter','lever clearance','travel']),
 'TriggerGuard':(['prepare stock','machine or form guard','finish mounting interfaces'],['guard clearance','mounting pattern','edge condition']),
 'ContactSafety':(['prepare stock','machine contact surface and sliding guide','deburr'],['travel','guide clearance','contact-face position']),
 'Cap':(['prepare round stock','turn cap and sealing surfaces','machine fastener and valve interfaces'],['sealing face','outer diameter','hole pattern']),
 'Grip':(['prepare stock or molding blank','form grip envelope','machine or form housing interface'],['grip envelope','mounting interface','edge condition']),
 'GripLeg':(['prepare stock','form or machine grip support','machine interfaces'],['interface position','clearance to magazine','edge condition']),
 'Fastener':(['select compatible commercial fastener','verify declared geometry and collation'],['nail length and shank diameter','head geometry','collation specification']),
}

def main():
 p=argparse.ArgumentParser();p.add_argument('--design',type=Path,required=True);p.add_argument('--bom',type=Path,required=True);p.add_argument('--out',type=Path,required=True);a=p.parse_args()
 raw=a.design.read_bytes();bom=json.loads(a.bom.read_text());rows=bom['rows'];names=[x['definition'] for x in rows]
 if len(names)!=len(set(names)) or set(names)!=set(ROUTES): raise ValueError('native BOM definitions differ from the expected conceptual model')
 records=[]
 for row in rows:
  name=row['definition'];ops,checks=ROUTES[name]
  records.append({'component':name,'native_component_ids':row['components'],'native_count':row['count'],
    'material':{'status':'unknown','native_value':row['material']},'supply':'candidate_purchase' if name in ('Fastener','FeedSpring') else 'unknown',
    'candidate_operations':ops,'inspection_characteristics':checks,'route_status':'not_verified',
    'unresolved':['material and specification','feature tolerances','machine and tooling capability','setup and access','inspection method and uncertainty']})
 out={'schema_version':1,'design_sha256':hashlib.sha256(raw).hexdigest(),'design_path':str(a.design.resolve()),'source_bom_path':str(a.bom.resolve()),
      'components':records,'unresolved_system':['actual pneumatic losses and impact energy','feed timing and reliability','trigger/contact interlock','interference and contact','pressure and durability verification','actual strip collation geometry and feed'],
      'scope':'conceptual manufacturing worklist for native BOM; all process and physical claims remain unverified'}
 a.out.write_text(json.dumps(out,indent=2)+'\n');print(json.dumps({'status':'created','components':len(records),'design_sha256':out['design_sha256'],'out':str(a.out)}))
if __name__=='__main__':main()
