#!/usr/bin/env python3
"""Minimal MCP fake for bridge connection routing tests; not a SolidCraft server."""
import json,os,sys
assert '--connect' in sys.argv and '--headless' not in sys.argv
for line in sys.stdin:
 request=json.loads(line)
 if 'id' not in request: continue
 method=request['method'];params=request.get('params',{})
 if method=='initialize': value={'protocolVersion':'2025-03-26'}
 elif method=='tools/call':
  tool=params['name'];args=params['arguments']
  if tool=='version': result={'mode':os.environ.get('FAKE_SOLID_MODE','app'),'version':'test','commit':'fixture'}
  elif tool=='execute':
   command=args['command']
   if command=='document.revision':result={'document_id':'desktop-document','revision':17}
   elif command=='document.list':result={'active_document_id':os.environ.get('FAKE_SOLID_ACTIVE','desktop-document'),'start_page':False}
   elif command=='document.inspect':result={'bodies':[]}
   else:raise RuntimeError(command)
  else:raise RuntimeError(tool)
  value={'structuredContent':{'result':result}}
 else: raise RuntimeError(method)
 print(json.dumps({'jsonrpc':'2.0','id':request['id'],'result':value}),flush=True)
