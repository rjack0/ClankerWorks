#!/usr/bin/env python3
"""Warm local audio-file-to-explicit-engineering-command session; not general or streaming speech.

Uses an explicitly supplied existing Whisper model file, never downloads one. Each JSON
line is {"audio":"..."}; responses include transcript, interpretation and CAD receipt.
Unrecognized transcripts do not change the design. Supported mutations are saved.
"""
import argparse
import json
from pathlib import Path
import sys
import time
import torch
import whisper
from engineering_intent_bridge import Bridge, ToolError, parse_transcript


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for name in ('model','cli'):p.add_argument('--'+name,required=True)
    for name in ('load-node','diameter-parameter'):p.add_argument('--'+name)
    target=p.add_mutually_exclusive_group(required=True)
    target.add_argument('--design',help='saved design for a headless session')
    target.add_argument('--connect',help='explicit desktop control address; never falls back to headless')
    p.add_argument('--threads',type=int,default=2)
    a=p.parse_args();model=Path(a.model).resolve()
    if not model.is_file() or a.threads<1:p.error('existing model and positive thread count required')
    torch.set_num_threads(a.threads)
    bridge=Bridge(a.cli,a.design,a.load_node,a.diameter_parameter,connect=a.connect)
    try:
        session=bridge.act({'action':'session_info'})
        if a.connect is not None and not session.get('visible_match'):
            raise RuntimeError('pinned desktop document is not the visible design')
        start=time.perf_counter();network=whisper.load_model(str(model),device='cpu');model_ms=(time.perf_counter()-start)*1000
        print(json.dumps({'status':'ready','model_load_ms':model_ms,'session':session}),flush=True)
        for line in sys.stdin:
            start=time.perf_counter();transcript=None
            try:
                request=json.loads(line)
                if not isinstance(request,dict) or set(request)!={'audio'} or not isinstance(request['audio'],str):raise ValueError('request requires only an audio path')
                audio=Path(request['audio']).resolve()
                if not audio.is_file():raise ValueError('audio file not found')
                t=time.perf_counter();transcript=network.transcribe(str(audio),language='en',fp16=False,beam_size=1,best_of=1,temperature=0,verbose=False)['text'];transcribe_ms=(time.perf_counter()-t)*1000
                try: interpreted=parse_transcript(transcript)
                except ValueError as error:
                    print(json.dumps({'status':'needs_interpretation','transcript':transcript,'reason':str(error),'model_mutated':False,'transcription_ms':transcribe_ms,'total_ms':(time.perf_counter()-start)*1000}),flush=True)
                    continue
                t=time.perf_counter();response=bridge.act({'action':'transcript','text':transcript});action_ms=(time.perf_counter()-t)*1000
                if response.get('status')!='executed':
                    print(json.dumps({'status':'not_executed','transcript':transcript,'interpreted':interpreted,'receipt':response.get('result'),
                        'transcription_ms':transcribe_ms,'bridge_action_ms':action_ms,'total_ms':(time.perf_counter()-start)*1000}),flush=True)
                    continue
                if interpreted['action']=='verify':
                    print(json.dumps({'status':'verification_result','transcript':transcript,'interpreted':interpreted,'receipt':response['result'],
                        'transcription_ms':transcribe_ms,'bridge_action_ms':action_ms,'total_ms':(time.perf_counter()-start)*1000}),flush=True)
                    continue
                try:saved=bridge.act({'action':'save'})
                except (ToolError,ValueError,RuntimeError,OSError) as error:
                    detail=error.result if isinstance(error,ToolError) else str(error)
                    print(json.dumps({'status':'committed_not_saved','transcript':transcript,'interpreted':interpreted,'receipt':response['result'],'save_error':detail}),flush=True)
                    break
                print(json.dumps({'status':'executed_and_saved','transcript':transcript,'interpreted':interpreted,'receipt':response['result'],'save':saved,
                    'transcription_ms':transcribe_ms,'bridge_action_ms':action_ms,'total_ms':(time.perf_counter()-start)*1000,
                    'scope':'audio file; explicit shaft-load or representative nailer-length/remaining-count grammar; transcription and physical assumptions unverified'}),flush=True)
            except ToolError as error:
                print(json.dumps({'status':'refused','transcript':transcript,'receipt':error.result}),flush=True)
            except (ValueError,OSError) as error:
                print(json.dumps({'status':'error','transcript':transcript,'reason':str(error)}),flush=True)
            except RuntimeError as error:
                print(json.dumps({'status':'unknown','transcript':transcript,'reason':str(error),'retry':'inspect document before retrying'}),flush=True)
                break
    finally:bridge.close()


if __name__=='__main__':main()
