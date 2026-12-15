#!/usr/bin/env python3
"""Check bridge screening requests without starting SolidCraft."""
import importlib.util
import math
import os
import sys
from pathlib import Path
import unittest

path=Path(os.environ.get('SOLIDCRAFT_AGENT_BRIDGE',Path(__file__).resolve().parents[1]/'agent-observe'/'engineering_intent_bridge.py'))
sys.path.insert(0, str(path.parent))
spec=importlib.util.spec_from_file_location('engineering_intent_bridge',path)
module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)


class ScreenBridgeTest(unittest.TestCase):
    def setUp(self):
        self.bridge=module.Bridge.__new__(module.Bridge)
        self.bridge.load_node='load';self.bridge.diameter_parameter='shaft_od';self.calls=[]
        def call(tool,args):
            self.calls.append((tool,args))
            if tool=='execute': return {'document_id':'doc','revision':42}
            if args['action']=='change_load': return {'status':'committed','result_revision':43}
            if args['action']=='screen_range':
                r=args['range'];loads=[r['start_newton']+i*r['step_newton'] for i in range(r['count'])]
                values=[(math.sqrt(x),i) for i,x in enumerate(loads) if x>0]
                def endpoint(pair):
                    value,i=pair
                    return {'index':i,'diameter_m':value,'load_newton':loads[i]}
                return {'status':'screened','document':'doc','revision':42,'graph_revision':7,'count':len(loads),'accepted':len(values),'rejected':len(loads)-len(values),'minimum':endpoint(min(values)) if values else None,'maximum':endpoint(max(values)) if values else None,'scope':'screen only'}
            values=[math.sqrt(x) if x>0 else None for x in args['loads_newton']]
            return {'status':'screened','document':'doc','revision':42,'graph_revision':7,'count':len(values),'accepted':sum(v is not None for v in values),'diameters_m':values,'scope':'screen only'}
        self.bridge.call=call

    def test_uses_explicit_units_and_revision(self):
        result=self.bridge.act({'action':'screen_loads','values':[1,2.5,0],'unit':'kN'})
        self.assertEqual(result['count'],3)
        tool,args=self.calls[-1]
        self.assertEqual(tool,'engineering_shaft')
        self.assertEqual(args,{'action':'screen_loads','document':'doc','revision':42,'load_node':'load','loads_newton':[1000,2500,0]})

    def test_rejects_invalid_without_calling_backend(self):
        bad=[{'action':'screen_loads','values':[],'unit':'N'},
             {'action':'screen_loads','values':[1]*10001,'unit':'N'},
             {'action':'screen_loads','values':[True],'unit':'N'},
             {'action':'screen_loads','values':[math.inf],'unit':'N'},
             {'action':'screen_loads','values':[10**400],'unit':'kN'},
             {'action':'screen_loads','values':[1],'unit':'lb'},
             {'action':'screen_loads','values':[1],'unit':'N','extra':1}]
        for intent in bad:
            with self.subTest(intent=str(intent)[:100]), self.assertRaises(ValueError): self.bridge.act(intent)
        self.assertEqual(self.calls,[])

    def test_compact_range_reports_extrema_and_rejected_count(self):
        result=self.bridge.act({'action':'screen_range','start':-1,'step':1,'count':4,'unit':'kN'})
        self.assertEqual((result['count'],result['accepted'],result['rejected']),(4,2,2))
        self.assertEqual(result['minimum']['index'],2)
        self.assertEqual(result['maximum']['index'],3)
        self.assertEqual(result['maximum']['load_newton'],2000)
        self.assertNotIn('diameters_m',result)
        self.assertEqual(self.calls[-1][1]['range'],{'start_newton':-1000,'step_newton':1000,'count':4})
        self.assertNotIn('loads_newton',self.calls[-1][1])

    def test_range_refuses_malformed_without_dispatch(self):
        base={'action':'screen_range','start':1,'step':1,'count':10,'unit':'N'}
        for key,value in [('count',0),('count',10001),('count',True),('step',math.inf),('start',10**400),('unit','lb')]:
            item={**base,key:value}
            with self.subTest(key=key), self.assertRaises(ValueError): self.bridge.act(item)
        self.assertEqual(self.calls,[])

    def test_explicit_transcript_dispatches_and_preserves_interpretation(self):
        result=self.bridge.act({'action':'transcript','text':'Set the shaft load to 2 KN.'})
        self.assertEqual(result['interpreted'],{'action':'set_load','value':2.0,'unit':'kN'})
        self.assertEqual(self.calls[-1][1]['load_newton'],2000.0)
        self.assertEqual(result['result']['status'],'committed')
        joined=self.bridge.act({'action':'transcript','text':'Set the shaft load to 2kN.'})
        self.assertEqual(joined['interpreted'],{'action':'set_load','value':2.0,'unit':'kN'})
        self.assertEqual(self.calls[-1][1]['load_newton'],2000.0)

    def test_ambiguous_or_misheard_transcript_never_dispatches(self):
        texts=['Send the shaft loaded to Kyla Yutus','Set the shaft load to two or three kilonewtons',
               'Set the load to 2 kN','Set the shaft load to 2 kN and delete the part','Set the shaft load to 0 N','Set the shaft load to 2 kg','Set the shaft load to 3 kW']
        for text in texts:
            with self.subTest(text=text),self.assertRaises(ValueError):self.bridge.act({'action':'transcript','text':text})
        self.assertEqual(self.calls,[])

    def test_paraphrased_explicit_load_and_verification(self):
        for text in ('Set the load on the shaft to 2 kN', 'Change load of the spindle to two kilonewtons'):
            with self.subTest(text=text):
                self.assertEqual(module.parse_transcript(text), {'action':'set_load','value':2,'unit':'kN'})
        for text in ('Verify the shaft', 'revalidate spindle model', 'check the shaft model'):
            with self.subTest(text=text): self.assertEqual(module.parse_transcript(text), {'action':'verify'})
        for text in ('increase the load', 'verify the gear', 'check shaft and delete the model', 'set the load on shaft to 2 kN or 3 kN'):
            with self.subTest(text=text), self.assertRaises(ValueError): module.parse_transcript(text)

    def test_manufacturing_batch_revalidates_once_and_refuses_invalid_up_front(self):
        spec={'material':'steel','stock_diameter_mm':24,'stock_length_mm':130,'radial_allowance_mm':1,'facing_allowance_mm':2,'grip_length_mm':20,'machine_max_diameter_mm':50,'machine_max_workpiece_length_mm':200,'od_tolerance_mm':0.1,'length_tolerance_mm':0.2,'bore_tolerance_mm':None,'inspection_uncertainty_mm':0.02,'turning_tooling':True,'boring_tooling':None,'workholding':True}
        receipt={'status':'pass','document':'doc','revision':42,'manufacturing_requirements':{'document_revision':42,'inspection':{'outside_diameter_nominal_mm':20,'length_nominal_mm':100,'bore_diameter_nominal_mm':0}}}
        calls=[]
        def call(tool,args):
            calls.append((tool,args))
            return {'document_id':'doc','revision':42} if tool=='execute' else receipt
        self.bridge.call=call
        small={**spec,'stock_diameter_mm':21};unknown={**spec,'workholding':None}
        result=self.bridge.act({'action':'screen_shaft_manufacturing','specs':[spec,small,unknown]})
        self.assertEqual((result['conditional_pass'],result['failed'],result['unknown']),(1,1,1))
        self.assertEqual([r['status'] for r in result['outcomes']],['conditional_pass','fail','unknown'])
        self.assertEqual(len(calls),2)
        calls.clear()
        with self.assertRaises(ValueError): self.bridge.act({'action':'screen_shaft_manufacturing','specs':[spec,{**spec,'extra':0}]})
        self.assertEqual(calls,[])

    def test_observation_checks_identity_before_and_after(self):
        calls=[]
        def call(tool,args):
            calls.append((tool,args))
            if tool=='engineering_shaft': return {'status':'pass','document':'doc','revision':42}
            if args['command']=='document.inspect': return {'bodies':[{'name':'Shaft'}]}
            return {'document_id':'doc','revision':42}
        self.bridge.call=call
        result=self.bridge.act({'action':'observe_engineering'})
        self.assertEqual(result['document'],'doc');self.assertEqual(result['revision'],42)
        self.assertEqual(result['verification']['status'],'pass');self.assertEqual(len(calls),4)
        def changed(tool,args):
            result=call(tool,args)
            if tool=='execute' and args['command']=='document.revision' and len(calls)==4: result['revision']=43
            return result
        calls.clear();self.bridge.call=changed
        with self.assertRaisesRegex(RuntimeError,'changed during'): self.bridge.act({'action':'observe_engineering'})

    def test_observation_returns_unknown_verification_without_closing_bridge(self):
        def call(tool,args):
            if tool=='engineering_shaft':raise module.ToolError({'status':'unknown','reason':'no saved engineering graph','document':'doc','requested_revision':42})
            if args['command']=='document.inspect':return {'bodies':[]}
            return {'document_id':'doc','revision':42}
        self.bridge.call=call
        result=self.bridge.act({'action':'observe_engineering'})
        self.assertEqual(result['status'],'observed');self.assertEqual(result['verification']['status'],'unknown')
        self.assertEqual(result['verification']['reason'],'no saved engineering graph')

    def test_preview_forces_rollback_and_checks_revision(self):
        calls=[]
        def call(tool,args):
            calls.append((tool,args))
            if tool=='batch':return {'rolled_back':True,'expectation':{'ok':True}}
            return {'document_id':'doc','revision':42}
        self.bridge.call=call
        out=self.bridge.act({'action':'preview_batch','commands':[{'command':'solid.box','params':{'length':1,'width':1,'height':1}}],'expect':{'volume_mm3':1}})
        self.assertEqual(out['status'],'preview_pass');self.assertTrue(calls[1][1]['dry_run'])
        self.assertEqual(len(calls),3)
        with self.assertRaises(ValueError): self.bridge.act({'action':'preview_batch','commands':[{}],'expect':{'tol':0.01}})
        self.bridge.call=lambda tool,args: {'rolled_back':False,'expectation':{'ok':True}} if tool=='batch' else {'document_id':'doc','revision':42}
        with self.assertRaisesRegex(RuntimeError,'rollback'):self.bridge.act({'action':'preview_batch','commands':[{}],'expect':{'volume_mm3':1}})

    def test_checked_batch_previews_before_commit_and_reports_uncertain_failure(self):
        calls=[]
        def call(tool,args):
            calls.append((tool,args))
            if tool=='batch': return {'rolled_back':True,'expectation':{'ok':True}} if args.get('dry_run') else {'expectation':{'ok':True}}
            if args['command']=='edit.checkpoint': return {'checkpoint':7}
            if args['command']=='edit.restore_checkpoint': return {'checkpoint':7,'restored':not args['params'].get('forget',False)}
            return {'document_id':'doc','revision':42 if len(calls)<6 else 43}
        self.bridge.call=call
        intent={'action':'apply_checked_batch','commands':[{'command':'solid.box','params':{'length':1,'width':1,'height':1}}],'expect':{'volume_mm3':1}}
        out=self.bridge.act(intent);self.assertEqual(out['status'],'committed');self.assertEqual(out['result_revision'],43)
        self.assertTrue(calls[1][1]['dry_run']);self.assertNotIn('dry_run',calls[4][1])
        calls.clear()
        def fails(tool,args):
            if tool=='batch' and not args.get('dry_run'):raise module.ToolError({'status':'error'})
            return call(tool,args)
        self.bridge.call=fails;out=self.bridge.act(intent)
        self.assertEqual(out['status'],'rolled_back')
        def restore_fails(tool,args):
            if tool=='batch' and not args.get('dry_run'):raise module.ToolError({'status':'error'})
            if tool=='execute' and args['command']=='edit.restore_checkpoint':raise module.ToolError({'error':'restore refused'})
            return call(tool,args)
        calls.clear();self.bridge.call=restore_fails;out=self.bridge.act(intent)
        self.assertEqual(out['status'],'restore_failed');self.assertEqual(out['retry'],'inspect state before retrying')

    def test_direct_profile_allows_only_reviewed_sequence(self):
        steps=[{'command':'sketch.create','params':{'plane':'XY'}},{'command':'sketch.line','params':{'points':[[0,0],[1,0],[0,1],[0,0]]}},{'command':'sketch.finish','params':{}},{'command':'solid.extrude','params':{'distance':1,'operation':'new'}}]
        calls=[]
        def call(tool,args):
            calls.append((tool,args))
            if tool=='batch':return {'expectation':{'ok':True}}
            if args['command']=='edit.checkpoint':return {'checkpoint':7}
            if args['command']=='edit.restore_checkpoint':return {'restored':False}
            return {'document_id':'doc','revision':42 if len(calls)==1 else 43}
        self.bridge.call=call
        r=self.bridge.act({'action':'apply_profile_batch','commands':steps,'expect':{'bodies':1}})
        self.assertEqual(r['status'],'committed');self.assertIsNone(r['preview'])
        self.assertFalse(any(tool=='batch' and arg.get('dry_run') for tool,arg in calls))
        steps[3]['params']['operation']='cut';calls.clear()
        with self.assertRaises(ValueError):self.bridge.act({'action':'apply_profile_batch','commands':steps,'expect':{'bodies':1}})
        self.assertEqual(calls,[])

    def test_discovery_dispatches_read_only_and_rejects_bad_inputs(self):
        calls=[]
        self.bridge.call=lambda tool,args: calls.append((tool,args)) or {'tool':tool}
        self.bridge.request=lambda method,args: calls.append((method,args)) or {'tools':[]}
        self.assertEqual(self.bridge.act({'action':'discover','kind':'version'})['tool'],'version')
        self.assertEqual(self.bridge.act({'action':'discover','kind':'find','query':'extrude'})['tool'],'find_commands')
        self.assertEqual(self.bridge.act({'action':'discover','kind':'describe','query':'solid.extrude'})['tool'],'describe_command')
        self.assertEqual(self.bridge.act({'action':'discover','kind':'tools'}),{'tools':[]})
        self.assertEqual([x[0] for x in calls],['version','find_commands','describe_command','tools/list'])
        for bad in ({'action':'discover','kind':'find','query':''},{'action':'discover','kind':'version','query':'x'},{'action':'discover','kind':'execute'}):
            with self.subTest(bad=bad),self.assertRaises(ValueError):self.bridge.act(bad)

    def test_desktop_scope_is_pinned_and_wrong_visible_tab_is_refused(self):
        self.bridge.pinned_document='doc'
        self.bridge.connected_app={'mode':'app','document':'doc'}
        sent=[]
        def request(method,params):
            sent.append((method,params))
            return {'structuredContent':{'result':{'document_id':'doc','revision':42}}}
        self.bridge.request=request
        self.bridge.call=module.Bridge.call.__get__(self.bridge,module.Bridge)
        self.bridge.call('execute',{'command':'document.revision'})
        self.assertEqual(sent[0][1]['arguments']['document'],'doc')
        with self.assertRaises(ValueError):self.bridge.call('execute',{'command':'document.revision','document':'other'})
        def wrong(tool,args):
            if args.get('command')=='document.list':return {'active_document_id':'other','start_page':False}
            return {'document_id':'doc','revision':42}
        self.bridge.call=wrong
        with self.assertRaisesRegex(RuntimeError,'not the visible'):self.bridge.act({'action':'inspect'})
        self.assertFalse(self.bridge.act({'action':'session_info'})['visible_match'])


if __name__=='__main__': unittest.main()
