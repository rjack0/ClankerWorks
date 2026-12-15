#!/usr/bin/env python3
"""Transcribe one supplied audio file locally and execute one explicit shaft-load request.

This is not a streaming microphone interface or general language understanding. The
Whisper executable and existing local model file must be supplied; it downloads nothing.
The full transcript and interpreted command are returned with the transaction receipt.
"""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile
import time

from engineering_intent_bridge import Bridge, ToolError, parse_transcript


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for name in ('audio','model','whisper','cli','design','load-node','diameter-parameter'):p.add_argument('--'+name,required=True)
    p.add_argument('--threads',type=int,default=2)
    a=p.parse_args()
    audio=Path(a.audio).resolve();model=Path(a.model).resolve()
    if not audio.is_file() or not model.is_file() or a.threads<1: p.error('audio and existing model must be files; threads must be positive')
    started=time.perf_counter()
    with tempfile.TemporaryDirectory(prefix='solidcraft-transcript-') as folder:
        command=[a.whisper,str(audio),'--model',str(model),'--device','cpu','--language','en','--fp16','False',
            '--beam_size','1','--best_of','1','--temperature','0','--threads',str(a.threads),'--output_dir',folder,'--output_format','json','--verbose','False']
        run=subprocess.run(command,capture_output=True,text=True,timeout=180)
        if run.returncode: raise RuntimeError('transcription failed: '+run.stderr[-2000:])
        transcript=json.loads((Path(folder)/(audio.stem+'.json')).read_text())['text']
    transcribe_ms=(time.perf_counter()-started)*1000
    try: interpreted=parse_transcript(transcript)
    except ValueError as error:
        print(json.dumps({'status':'needs_interpretation','transcript':transcript,'reason':str(error),'transcription_ms':transcribe_ms,'model_mutated':False}))
        return
    bridge=Bridge(a.cli,a.design,a.load_node,a.diameter_parameter)
    try:
        action_start=time.perf_counter();receipt=bridge.act({'action':'transcript','text':transcript});action_ms=(time.perf_counter()-action_start)*1000
        try: saved=bridge.act({'action':'save'})
        except (ToolError,ValueError,RuntimeError,OSError) as error:
            detail=error.result if isinstance(error,ToolError) else str(error)
            print(json.dumps({'status':'committed_not_saved','transcript':transcript,'interpreted':interpreted,'receipt':receipt['result'],'save_error':detail}))
            return
    finally: bridge.close()
    print(json.dumps({'status':'executed_and_saved','transcript':transcript,'interpreted':interpreted,'receipt':receipt['result'],'save':saved,
        'transcription_ms':transcribe_ms,'bridge_action_ms':action_ms,'total_ms':(time.perf_counter()-started)*1000,
        'scope':'single audio file; narrow explicit shaft-load grammar; transcription and physical assumptions unverified'}))


if __name__=='__main__':main()
