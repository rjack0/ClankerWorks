import argparse,json,math,subprocess,tempfile,time
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--cli',required=True);args=p.parse_args();cli=str(Path(args.cli).resolve());start=time.perf_counter()
def run(a):return subprocess.run([cli,*a],capture_output=True,text=True,check=True,timeout=120)
with tempfile.TemporaryDirectory(prefix='solidcraft-headless-smoke-') as d:
 d=Path(d); initial=d/'initial.sc';modified=d/'modified.sc'
 program={'commands':[{'command':'parameters.add','params':{'name':'length','expression':'10 mm'}},{'command':'solid.box','params':{'length':'length','width':20,'height':30,'body_name':'HeadlessBox'}}]};(d/'create.json').write_text(json.dumps(program));run(['run',str(d/'create.json'),'--save',str(initial)])
 (d/'edit.json').write_text(json.dumps({'commands':[{'command':'parameters.change','params':{'name':'length','expression':'15 mm'}}]}));run(['run',str(d/'edit.json'),'--in',str(initial),'--save',str(modified)])
 result=json.loads(run(['eval',str(modified)]).stdout);body=next(x for x in result['bodies'] if x['name']=='HeadlessBox');assert body['closed'] and math.isclose(body['volume_mm3'],9000,abs_tol=1e-5),body
 server=subprocess.Popen([cli,'mcp','--headless','--structured','--in',str(modified)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,bufsize=1)
 def request(i,method,params):
  server.stdin.write(json.dumps({'jsonrpc':'2.0','id':i,'method':method,'params':params})+'\n');server.stdin.flush()
  for line in server.stdout:
   msg=json.loads(line)
   if msg.get('id')==i:
    if 'error' in msg:raise RuntimeError(msg['error'])
    return msg['result']
  raise RuntimeError('MCP ended: '+server.stderr.read())
 try:
  request(1,'initialize',{'protocolVersion':'2025-03-26','capabilities':{},'clientInfo':{'name':'headless-smoke','version':'1'}})
  server.stdin.write(json.dumps({'jsonrpc':'2.0','method':'notifications/initialized'})+'\n');server.stdin.flush()
  inspected=request(2,'tools/call',{'name':'execute','arguments':{'command':'inspect.measure','params':{}}});
  if inspected.get('isError'):raise RuntimeError(str(inspected))
  content=inspected.get('structuredContent',inspected);measured=content['result']['bodies'];assert any(b.get('name')=='HeadlessBox' and math.isclose(b.get('volume_mm3',0),9000,abs_tol=1e-5) for b in measured),content;print(json.dumps({'status':'pass','elapsed_ms':round((time.perf_counter()-start)*1000,1),'volume_mm3':body['volume_mm3'],'mcp_inspect':content},indent=2))
 finally:
  server.terminate();server.wait(timeout=10)
