#!/usr/bin/env python3
"""Structured-intent bridge to a warm SolidCraft session, not speech recognition.

Reads newline-delimited JSON and owns one warm headless or explicitly connected desktop session. For shaft
changes the caller provides the saved graph's load-node and diameter-parameter names. Unknown
actions, fields, and units fail closed. A lost mutation reply is never retried.
"""
import argparse
import json
import math
from pathlib import Path
import re
import subprocess
import sys
import engineering_manufacturing
import engineering_nailer
import engineering_nailer_feed
import engineering_feed_screen
import engineering_nailer_package
import engineering_native_program
import engineering_worker_beam
import engineering_program_store
import engineering_episode_templates
import engineering_program


class ToolError(Exception):
    def __init__(self, result):
        self.result = result


def parse_transcript(text):
    """Recognize explicit shaft-load and shaft-verification requests; refuse ambiguity."""
    if not isinstance(text,str) or len(text)>512: raise ValueError('transcript must be text of at most 512 characters')
    words={'zero':0,'one':1,'two':2,'three':3,'four':4,'five':5,'six':6,'seven':7,'eight':8,'nine':9,'ten':10,
        'eleven':11,'twelve':12,'thirteen':13,'fourteen':14,'fifteen':15,'sixteen':16,'seventeen':17,'eighteen':18,'nineteen':19,'twenty':20}
    normalized=' '.join(text.lower().strip().split()).rstrip('.!?')
    nail=re.fullmatch(r'(?:set|change) (?:the )?(?:maximum |max )?(?:nail|fastener) length to (\d+(?:\.\d+)?)\s*(mm|millimeters?|millimetres?|in|inches?|inch)',normalized)
    if nail:
        amount,unit=nail.groups()
        return {'action':'set_nailer_length','value':float(amount),'unit':'mm' if unit.startswith('m') else 'in'}
    count=re.fullmatch(r'(?:set|change) (?:the )?(?:remaining nails|nails remaining|loaded nails) to (\d+|[a-z]+(?:[ -][a-z]+)?)',normalized)
    if count:
        quantity=count.group(1)
        parts=quantity.replace('-', ' ').split()
        tens={'twenty':20,'thirty':30,'forty':40,'fifty':50,'sixty':60,'seventy':70,'eighty':80,'ninety':90}
        value=int(quantity) if quantity.isdigit() else words.get(quantity,tens.get(quantity))
        if value is None and len(parts)==2 and parts[0] in tens and parts[1] in words and words[parts[1]]<10:value=tens[parts[0]]+words[parts[1]]
        if value is None:raise ValueError('unsupported remaining nail count')
        return {'action':'set_nailer_remaining','count':value}
    if re.fullmatch(r'(?:verify|revalidate|check) (?:the )?(?:shaft|spindle)(?: model)?', normalized):
        return {'action':'verify'}
    match=re.fullmatch(r'(?:set|change) (?:(?:the )?(?:shaft|spindle) load|(?:the )?load (?:on|of) (?:the )?(?:shaft|spindle)) to (?:(\d+(?:\.\d+)?)\s*|([a-z]+)\s+)(n|newtons?|kn|kilonewtons?|kilo newtons?)',normalized)
    if not match: raise ValueError('unsupported or ambiguous transcript; specify shaft load, number, and N or kN')
    numeric,word,unit=match.groups();quantity=numeric or word
    if quantity in words: value=words[quantity]
    elif re.fullmatch(r'\d+(?:\.\d+)?',quantity): value=float(quantity)
    else: raise ValueError('unsupported quantity in transcript')
    if not math.isfinite(value) or value<=0: raise ValueError('load must be positive and finite')
    return {'action':'set_load','value':value,'unit':'kN' if unit.startswith('k') else 'N'}


class Bridge:
    def __init__(self, cli, design, load_node, diameter_parameter, allow_paths=(), connect=None):
        self.load_node, self.diameter_parameter = load_node, diameter_parameter
        self.pinned_document = None
        self.connected_app = None
        if connect is not None and (not isinstance(connect,str) or not connect.strip()):
            raise ValueError('desktop connection requires a nonempty control address')
        if connect is not None and design:
            raise ValueError('desktop connection uses its active document; --design is headless only')
        args = [cli, 'mcp', '--structured']
        if connect is not None: args.extend(['--connect', connect])
        else: args.append('--headless')
        if design:
            args.extend(['--in', design, '--allow-path', str(Path(design).resolve().parent)])
        for path in allow_paths:
            args.extend(['--allow-path', str(Path(path).resolve())])
        self.proc = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
        self.seq = 0
        try:
            self.request('initialize', {'protocolVersion':'2025-03-26','capabilities':{},'clientInfo':{'name':'engineering-intent-bridge','version':'0.1'}})
            self.proc.stdin.write(json.dumps({'jsonrpc':'2.0','method':'notifications/initialized'})+'\n')
            self.proc.stdin.flush()
            if connect is not None:
                info=self.call('version',{})
                if not isinstance(info,dict) or info.get('mode')!='app': raise RuntimeError('explicit desktop connection did not reach an application')
                identity=self.call('execute',{'command':'document.revision'})
                if not isinstance(identity,dict) or not isinstance(identity.get('document_id'),str) or not identity['document_id'] or type(identity.get('revision'))!=int:
                    raise RuntimeError('desktop did not report a valid document identity and revision')
                self.pinned_document=identity['document_id']
                self.connected_app={'mode':'app','address':connect,'version':info.get('version'),'commit':info.get('commit'),'document':self.pinned_document,'revision_at_connect':identity['revision'],
                    'scope':'app-reported commit does not identify uncommitted source or establish rendered frame'}
        except Exception:
            self.close()
            raise

    def request(self, method, params):
        self.seq += 1
        self.proc.stdin.write(json.dumps({'jsonrpc':'2.0','id':self.seq,'method':method,'params':params})+'\n')
        self.proc.stdin.flush()
        while line := self.proc.stdout.readline():
            reply = json.loads(line)
            if reply.get('id') == self.seq:
                if 'error' in reply: raise RuntimeError(str(reply['error']))
                return reply['result']
        raise RuntimeError('MCP connection ended; mutation outcome may be unknown; do not retry blindly')

    def call(self, tool, arguments):
        target=getattr(self,'pinned_document',None)
        if target is not None and tool in ('execute','batch','engineering_episode','engineering_shaft'):
            if arguments.get('document',target)!=target: raise ValueError('cannot target a different desktop document')
            arguments={**arguments,'document':target}
        result = self.request('tools/call', {'name':tool,'arguments':arguments})
        if result.get('isError'): raise ToolError(result.get('structuredContent', {}).get('result', result))
        return result['structuredContent']['result']

    def act(self, intent):
        if not isinstance(intent, dict): raise ValueError('intent must be an object')
        action = intent.get('action')
        if action == 'apply_worker_beam':
            if set(intent)!={'action','state','document','revision','feature_id'}:raise ValueError('apply_worker_beam requires state, document, revision and feature_id')
            return engineering_worker_beam.execute(self,intent['state'],intent['document'],intent['revision'],intent['feature_id'])
        if action in ('store_episode_template','execute_episode_template'):
            if getattr(self,'pinned_document',None) is not None:
                view=self.call('execute',{'command':'document.list','params':{}})
                if view.get('active_document_id')!=self.pinned_document or view.get('start_page') is not False:raise RuntimeError('pinned document is not visible')
            if action=='store_episode_template':
                if set(intent)!={'action','name','template'}:raise ValueError('store_episode_template requires name and template')
                return engineering_episode_templates.store(self,intent['name'],intent['template'])
            if set(intent) not in ({'action','name'},{'action','name','inputs'}):raise ValueError('execute_episode_template requires name and optional inputs')
            return engineering_episode_templates.execute(self,intent['name'],intent.get('inputs',{}),ToolError)
        if action in ('store_native_program','prepare_saved_native_program','execute_saved_native_program'):
            if getattr(self,'pinned_document',None) is not None:
                view=self.call('execute',{'command':'document.list','params':{}})
                if view.get('active_document_id')!=self.pinned_document or view.get('start_page') is not False:raise RuntimeError('pinned document is not visible')
            if action=='store_native_program':
                if set(intent)!={'action','name','program'}:raise ValueError('store_native_program requires name and program')
                if getattr(self,'pinned_document',None) is not None and (not isinstance(intent['program'],dict) or intent['program'].get('document')!=self.pinned_document):raise ValueError('program targets another document')
                return engineering_program_store.store(self,intent['name'],intent['program'])
            if set(intent) not in ({'action','name'},{'action','name','changes'}):raise ValueError('saved native program requires name and optional changes')
            prepared=engineering_program_store.prepare(self,intent['name'],intent.get('changes'))
            if action=='prepare_saved_native_program':return prepared
            return engineering_native_program.execute(self,prepared['program'],ToolError)
        if action=='execute_native_program':
            if set(intent)!={'action','program'}:raise ValueError('execute_native_program requires action and program')
            if getattr(self,'pinned_document',None) is not None:
                view=self.call('execute',{'command':'document.list','params':{}})
                if view.get('active_document_id')!=self.pinned_document or view.get('start_page') is not False:raise RuntimeError('pinned document is not visible')
                if not isinstance(intent['program'],dict) or intent['program'].get('document')!=self.pinned_document:raise ValueError('program targets another document')
            return engineering_native_program.execute(self,intent['program'],ToolError)
        if action=='execute_program':
            if set(intent)!={'action','program'}:raise ValueError('execute_program requires action and program')
            if getattr(self,'pinned_document',None) is not None:
                view=self.call('execute',{'command':'document.list','params':{}})
                if view.get('active_document_id')!=self.pinned_document or view.get('start_page') is not False:
                    raise RuntimeError('pinned document is not visible; show it before proceeding')
                if intent['program'].get('document')!=self.pinned_document:raise ValueError('program targets another document')
            return engineering_program.execute(self,intent['program'],ToolError)
        if action=='session_info':
            if set(intent)!={'action'}: raise ValueError('session_info accepts only action')
            if getattr(self,'pinned_document',None) is None:return {'mode':'headless','document_pinned':False}
            view=self.call('execute',{'command':'document.list','params':{}})
            live=self.call('execute',{'command':'document.revision'})
            if live.get('document_id')!=self.pinned_document: raise RuntimeError('active desktop document changed; reconnect deliberately')
            return {**self.connected_app,'revision':live.get('revision'),'visible_document':view.get('active_document_id'),'start_page':view.get('start_page'),
                'visible_match':view.get('active_document_id')==self.pinned_document and view.get('start_page') is False}
        if action=='discover':
            if set(intent)-{'action','kind','query'} or 'kind' not in intent: raise ValueError('discover requires kind and optional query')
            kind=intent['kind'];query=intent.get('query')
            if kind in ('find','describe'):
                if not isinstance(query,str) or not query.strip() or len(query)>256: raise ValueError('discover requires a nonempty query')
                return self.call('find_commands',{'query':query,'limit':10,'detail':True}) if kind=='find' else self.call('describe_command',{'id':query})
            if query is not None: raise ValueError('query is only supported for find and describe')
            if kind=='version':return self.call('version',{})
            if kind=='tools':return self.request('tools/list',{})
            raise ValueError('unknown discovery kind')
        if action == 'transcript':
            if set(intent) != {'action','text'}: raise ValueError('transcript requires only action and text')
            interpreted=parse_transcript(intent['text'])
            result=self.act(interpreted)
            status='executed' if interpreted['action'] not in ('set_nailer_length','set_nailer_remaining') or result.get('status')=='committed' else 'not_executed'
            return {'status':status,'transcript':intent['text'],'interpreted':interpreted,'result':result}
        if action == 'set_nailer_remaining':
            if set(intent) not in ({'action','count'},{'action','count','feed_spec'}) or type(intent['count'])!=int or intent['count']<0:raise ValueError('remaining count must be a nonnegative integer and optional feed_spec')
            if 'feed_spec' in intent:engineering_feed_screen.validate(intent['feed_spec'])
        elif action == 'set_nailer_length':
            if set(intent)!={'action','value','unit'}:raise ValueError('set_nailer_length requires value and unit')
            value,unit=intent['value'],intent['unit']
            if type(value) not in (int,float) or unit not in ('mm','in'):raise ValueError('nailer length requires a finite number and mm or in')
            try: valid=math.isfinite(value) and 50.8<=value*(25.4 if unit=='in' else 1)<=88.9
            except OverflowError: valid=False
            if not valid:raise ValueError('representative fixture supports 50.8 through 88.9 mm')
        elif action == 'set_load':
            if not self.load_node or not self.diameter_parameter:
                raise ValueError('set_load requires explicit --load-node and --diameter-parameter')
            if set(intent) != {'action','value','unit'}: raise ValueError('set_load requires only action, value and unit')
            value, unit = intent['value'], intent['unit']
            if isinstance(value, bool) or not isinstance(value, (int,float)):
                raise ValueError('load must be a positive finite number')
            try:
                valid = math.isfinite(value) and value > 0
            except OverflowError:
                valid = False
            if not valid: raise ValueError('load must be a positive finite number')
            if unit not in ('N','kN'): raise ValueError('unit must be N or kN')
            load = value * (1000 if unit == 'kN' else 1)
            if not math.isfinite(load): raise ValueError('load conversion overflow')
        elif action == 'screen_range':
            if not self.load_node: raise ValueError('screen_range requires explicit --load-node')
            if set(intent) != {'action','start','step','count','unit'}: raise ValueError('screen_range requires only action, start, step, count and unit')
            start,step,count,unit = intent['start'],intent['step'],intent['count'],intent['unit']
            if isinstance(count,bool) or not isinstance(count,int) or not 1 <= count <= 10000: raise ValueError('count must be an integer from 1 to 10000')
            if unit not in ('N','kN'): raise ValueError('unit must be N or kN')
            if any(isinstance(v,bool) or not isinstance(v,(int,float)) for v in (start,step)): raise ValueError('start and step must be finite numbers')
            try:
                factor=1000 if unit=='kN' else 1
                first=start*factor; increment=step*factor
                if not math.isfinite(first) or not math.isfinite(increment): raise ValueError('range values must be finite')
                if not math.isfinite((count-1)*increment) or not math.isfinite(first+(count-1)*increment): raise ValueError('range values must be finite')
            except OverflowError: raise ValueError('range values must be finite') from None
        elif action == 'screen_loads':
            if not self.load_node: raise ValueError('screen_loads requires explicit --load-node')
            if set(intent) != {'action','values','unit'}: raise ValueError('screen_loads requires only action, values and unit')
            values, unit = intent['values'], intent['unit']
            if not isinstance(values,list) or not 1 <= len(values) <= 10000: raise ValueError('values requires 1 to 10000 numbers')
            if unit not in ('N','kN'): raise ValueError('unit must be N or kN')
            loads=[]
            for value in values:
                if isinstance(value,bool) or not isinstance(value,(int,float)): raise ValueError('loads must be finite numbers')
                try:
                    load=value*(1000 if unit=='kN' else 1)
                    if not math.isfinite(load): raise ValueError('loads must be finite numbers')
                except OverflowError: raise ValueError('loads must be finite numbers') from None
                loads.append(load)
        elif action == 'edit':
            if set(intent) != {'action', 'commands', 'requirements'}:
                raise ValueError('edit requires only action, commands and requirements')
            if not isinstance(intent['commands'], list) or not 1 <= len(intent['commands']) <= 128:
                raise ValueError('edit requires 1 to 128 commands')
            if not isinstance(intent['requirements'], list) or not 1 <= len(intent['requirements']) <= 32:
                raise ValueError('edit requires 1 to 32 explicit requirements')
        elif action == 'observe_nailer_package':
            if set(intent) not in ({'action'},{'action','feed_spec'}):raise ValueError('observe_nailer_package accepts action and optional feed_spec')
            if 'feed_spec' in intent:engineering_feed_screen.validate(intent['feed_spec'])
        elif action == 'screen_nailer_feed':
            if set(intent)!={'action','spec'}:raise ValueError('screen_nailer_feed requires action and spec')
            engineering_feed_screen.validate(intent['spec'])
        elif action == 'plan_shaft_manufacture':
            if set(intent) != {'action','spec'}: raise ValueError('plan_shaft_manufacture requires action and spec')
            engineering_manufacturing.validate_spec(intent['spec'])
        elif action == 'screen_shaft_manufacturing':
            if set(intent) != {'action','specs'} or not isinstance(intent['specs'],list) or not 1 <= len(intent['specs']) <= 1000:
                raise ValueError('screen_shaft_manufacturing requires 1 to 1000 specs')
            for spec in intent['specs']: engineering_manufacturing.validate_spec(spec)
        elif action == 'observe_engineering':
            if set(intent) not in ({'action'},{'action','spec'}): raise ValueError('observe_engineering accepts only action and optional manufacturing spec')
            if 'spec' in intent: engineering_manufacturing.validate_spec(intent['spec'])
        elif action in ('preview_batch','apply_checked_batch','apply_profile_batch'):
            if set(intent)!={'action','commands','expect'} or not isinstance(intent['commands'],list) or not 1<=len(intent['commands'])<=128 or not isinstance(intent['expect'],dict) or not ({'volume_mm3','bodies','bbox'} & set(intent['expect'])):
                raise ValueError('preview_batch requires 1 to 128 commands and nonempty expected measurements')
            if action=='apply_profile_batch':
                steps=intent['commands']; names=['sketch.create','sketch.line','sketch.finish','solid.extrude']
                if len(steps)!=4 or any(not isinstance(s,dict) or set(s)!={'command','params'} or s['command']!=name or not isinstance(s['params'],dict) for s,name in zip(steps,names)):
                    raise ValueError('profile batch requires create, line, finish, extrude in order')
                a,line,finish,extrude=(s['params'] for s in steps)
                if set(a)!={'plane'} or a['plane'] not in ('XY','XZ','YZ') or set(line)!={'points'} or set(finish) or set(extrude)!={'distance','operation'} or extrude['operation']!='new':
                    raise ValueError('profile batch contains unsupported options')
        elif action == 'save_as':
            if set(intent) != {'action', 'path'} or not isinstance(intent['path'], str) or not intent['path'].strip():
                raise ValueError('save_as requires only action and a non-empty path')
        elif action in ('verify', 'save', 'inspect'):
            if set(intent) != {'action'}: raise ValueError(f'{action} accepts only action')
        else: raise ValueError('unsupported action')
        if getattr(self,'pinned_document',None) is not None:
            view=self.call('execute',{'command':'document.list','params':{}})
            if view.get('active_document_id')!=self.pinned_document or view.get('start_page') is not False:
                raise RuntimeError('pinned document is not the visible desktop design; show it before proceeding')
        revision = self.call('execute', {'command':'document.revision'})
        if getattr(self,'pinned_document',None) is not None and revision.get('document_id')!=self.pinned_document:
            raise RuntimeError('active desktop document changed; reconnect deliberately')
        common = {'document':revision['document_id'], 'revision':revision['revision']}
        if action=='observe_nailer_package':
            observed=engineering_nailer._snapshot(self)
            feed=engineering_nailer_feed.snapshot(self)
            if observed['bom'] and next((x['quantity'] for x in observed['bom'] if x['component']=='Fastener'),0)!=feed['fastener_quantity']:raise RuntimeError('nailer observations disagree on quantity')
            screen=engineering_feed_screen.screen(feed,intent['feed_spec']) if 'feed_spec' in intent else None
            final=self.call('execute',{'command':'document.revision'})
            if final.get('document_id')!=common['document'] or final.get('revision')!=common['revision']:raise RuntimeError('document changed during package observation')
            return {'status':'observed',**common,'design':observed,'feed':feed,'feed_screen':screen,'manufacturing':engineering_nailer_package.worklist(observed)}
        if action=='screen_nailer_feed':
            state=engineering_nailer_feed.snapshot(self)
            result=engineering_feed_screen.screen(state,intent['spec'])
            final=self.call('execute',{'command':'document.revision'})
            if final.get('document_id')!=common['document'] or final.get('revision')!=common['revision']:raise RuntimeError('document changed during feed screen')
            return {'document':common['document'],'revision':common['revision'],'native':state,'screen':result}
        if action=='set_nailer_remaining':
            if 'feed_spec' in intent:engineering_feed_screen.screen(engineering_nailer_feed.snapshot(self),intent['feed_spec'])
            result=engineering_nailer_feed.change(self,revision['document_id'],revision['revision'],intent['count'],ToolError)
            if 'feed_spec' in intent and result.get('status')=='committed':result['feed_screen']=engineering_feed_screen.screen(result['after'],intent['feed_spec'])
            return result
        if action=='set_nailer_length':
            try: return engineering_nailer.change_length(self,common['document'],common['revision'],value,unit,ToolError)
            except engineering_nailer.ValidationError as error: raise ValueError(str(error)) from error
        if action in ('preview_batch','apply_checked_batch','apply_profile_batch'):
            result=None
            if action!='apply_profile_batch':
                result=self.call('batch',{'commands':intent['commands'],'expect':intent['expect'],'dry_run':True,'timings':True})
                if result.get('rolled_back') is not True or result.get('expectation',{}).get('ok') is not True:
                    raise RuntimeError('preview did not prove rollback and expected measurements')
                final=self.call('execute',{'command':'document.revision'})
                if final.get('document_id')!=common['document'] or final.get('revision')!=common['revision']:
                    raise RuntimeError('document changed during preview')
            if action in ('apply_checked_batch','apply_profile_batch'):
                checkpoint=self.call('execute',{'command':'edit.checkpoint','params':{}}).get('checkpoint')
                if type(checkpoint)!=int or checkpoint<1: raise RuntimeError('invalid checkpoint; batch was not committed')
                try:
                    applied=self.call('batch',{'commands':intent['commands'],'expect':intent['expect'],'rollback':True,'timings':True})
                    if not isinstance(applied,dict) or applied.get('expectation',{}).get('ok') is not True:
                        raise ToolError({'error':'commit outcome lacked passing expectation','result':applied})
                except ToolError as error:
                    observed=self.call('execute',{'command':'document.revision'})
                    if observed.get('document_id')!=common['document']:
                        return {'status':'restore_failed','reason':'document identity changed','error':error.result,'retry':'inspect state before retrying'}
                    try:
                        restored=self.call('execute',{'command':'edit.restore_checkpoint','params':{'checkpoint':checkpoint}})
                        after_restore=self.call('execute',{'command':'document.revision'})
                        if restored.get('restored') is not True or after_restore.get('document_id')!=common['document']:
                            raise RuntimeError('checkpoint restoration not confirmed')
                        return {'status':'rolled_back','document':common['document'],'base_revision':common['revision'],
                            'result_revision':after_restore.get('revision'),'error':error.result,'scope':'checkpoint restoration reported by engine'}
                    except (ToolError,RuntimeError,OSError) as restore_error:
                        return {'status':'restore_failed','document':common['document'],'error':error.result,
                            'restore_error':str(restore_error),'retry':'inspect state before retrying'}
                after=self.call('execute',{'command':'document.revision'})
                if after.get('document_id')!=common['document']:
                    raise RuntimeError('document identity changed during commit; inspect state before retrying')
                try:
                    self.call('execute',{'command':'edit.restore_checkpoint','params':{'checkpoint':checkpoint,'forget':True}})
                    checkpoint_cleanup='forgotten'
                except (ToolError,RuntimeError,OSError):
                    checkpoint_cleanup='unknown'
                return {'status':'committed','document':common['document'],'base_revision':common['revision'],
                    'result_revision':after.get('revision'),'preview':result,'commit':applied,
                    'checkpoint_cleanup':checkpoint_cleanup,
                    'scope':'batch expectation checked; checks do not prove physical fitness'}
            return {'status':'preview_pass',**common,'preview':result,'scope':'dry-run only; checks cover supplied expected measurements, not physical fitness'}
        if action == 'observe_engineering':
            design=self.call('execute', {'command':'document.inspect','params':{}})
            try: verified=self.call('engineering_shaft', {'action':'revalidate',**common})
            except ToolError as error:
                if not isinstance(error.result,dict) or error.result.get('status') not in ('unknown','fail'): raise
                verified=error.result
            verification_revision=verified.get('revision',verified.get('requested_revision'))
            if verified.get('document')!=common['document'] or verification_revision!=common['revision']:
                raise RuntimeError('shaft verification does not match requested document revision')
            manufacturing=None
            if 'spec' in intent:
                manufacturing=engineering_manufacturing.plan(verified,intent['spec']) if verified.get('status')=='pass' else {'status':'not_run','reason':'shaft verification did not pass'}
            final=self.call('execute', {'command':'document.revision'})
            if final.get('document_id')!=common['document'] or final.get('revision')!=common['revision']:
                raise RuntimeError('document changed during engineering observation')
            return {'status':'observed',**common,'design':design,'verification':verified,'manufacturing':manufacturing,
                    'scope':'read-only snapshot of declared checks; does not certify physical fitness or complete a design package'}
        if action in ('plan_shaft_manufacture','screen_shaft_manufacturing'):
            verified = self.call('engineering_shaft', {'action':'revalidate', **common})
            if verified.get('document') != common['document'] or verified.get('revision') != common['revision']:
                raise RuntimeError('shaft verification does not match requested document revision')
            if action == 'screen_shaft_manufacturing':
                outcomes=[]
                for index,spec in enumerate(intent['specs']):
                    result=engineering_manufacturing.plan(verified,spec)
                    outcomes.append({'index':index,'status':result['status'],'failed':result['failed'],'unknown':result['unknown']})
                return {'status':'screened','document':common['document'],'revision':common['revision'],
                    'count':len(outcomes),'conditional_pass':sum(r['status']=='conditional_pass' for r in outcomes),
                    'failed':sum(r['status']=='fail' for r in outcomes),'unknown':sum(r['status']=='unknown' for r in outcomes),
                    'outcomes':outcomes,'scope':'declared turned-blank feasibility only; no price, physical verification or candidate mutation'}
            return engineering_manufacturing.plan(verified, intent['spec'])
        if action == 'verify':
            return self.call('engineering_shaft', {'action':'revalidate', **common})
        if action == 'screen_loads':
            return self.call('engineering_shaft', {'action':'screen_loads',**common,'load_node':self.load_node,'loads_newton':loads})
        if action == 'screen_range':
            result=self.call('engineering_shaft', {'action':'screen_range',**common,'load_node':self.load_node,'range':{'start_newton':first,'step_newton':increment,'count':count}})
            accepted=result.get('accepted');rejected=result.get('rejected')
            if result.get('status')!='screened' or result.get('document')!=common['document'] or result.get('revision')!=common['revision'] or result.get('count')!=count or type(accepted)!=int or type(rejected)!=int or accepted<0 or rejected<0 or accepted+rejected!=count: raise RuntimeError('invalid screening receipt')
            for key in ('minimum','maximum'):
                endpoint=result.get(key)
                if accepted==0:
                    if endpoint is not None: raise RuntimeError('invalid screening endpoint')
                elif not isinstance(endpoint,dict) or type(endpoint.get('index'))!=int or not 0<=endpoint['index']<count or type(endpoint.get('diameter_m')) not in (int,float) or not math.isfinite(endpoint['diameter_m']) or endpoint['diameter_m']<=0 or type(endpoint.get('load_newton')) not in (int,float) or not math.isfinite(endpoint['load_newton']) or not math.isclose(endpoint['load_newton'],first+endpoint['index']*increment,rel_tol=1e-12,abs_tol=1e-12):
                    raise RuntimeError('invalid screening endpoint')
            return result
        if action == 'inspect':
            return self.call('execute', {'command':'document.inspect','params':{}})
        if action == 'edit':
            return self.call('engineering_episode', {**common, 'commands':intent['commands'], 'requirements':intent['requirements']})
        if action == 'save':
            saved = self.call('execute', {'command':'file.save', 'params':{}})
            return {'status':'saved', 'document':revision['document_id'], 'revision':revision['revision'], 'save':saved}
        if action == 'save_as':
            saved = self.call('execute', {'command':'file.save_as', 'params':{'path':intent['path']}})
            return {'status':'saved', 'document':revision['document_id'], 'revision':revision['revision'], 'save':saved}
        return self.call('engineering_shaft', {'action':'change_load', **common,
            'load_node':self.load_node,'load_newton':load,'diameter_parameter':self.diameter_parameter})

    def close(self):
        if self.proc.stdin and not self.proc.stdin.closed:
            try:self.proc.stdin.close()
            except (BrokenPipeError,OSError):pass
        if self.proc.poll() is None:self.proc.terminate()
        try:self.proc.wait(timeout=10)
        finally:
            if self.proc.stdout:self.proc.stdout.close()


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--cli', required=True)
    ap.add_argument('--allow-path', action='append', default=[])
    ap.add_argument('--connect', help='explicit desktop control address, e.g. 127.0.0.1:7878; no headless fallback')
    for arg in ('design','load-node','diameter-parameter'): ap.add_argument('--'+arg)
    a = ap.parse_args(); bridge = Bridge(a.cli,a.design,a.load_node,a.diameter_parameter,a.allow_path,connect=a.connect)
    try:
        for line in sys.stdin:
            try: print(json.dumps({'ok':True,'receipt':bridge.act(json.loads(line))}, allow_nan=False), flush=True)
            except ToolError as e: print(json.dumps({'ok':False,'receipt':e.result}, allow_nan=False), flush=True)
            except (ValueError, json.JSONDecodeError) as e: print(json.dumps({'ok':False,'error':str(e)}), flush=True)
            except (RuntimeError, OSError) as e:
                print(json.dumps({'ok':False,'outcome':'unknown','error':str(e),'retry':'inspect state before retrying'}), flush=True)
                break
    finally: bridge.close()


if __name__ == '__main__': main()
