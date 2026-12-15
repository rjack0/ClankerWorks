#!/usr/bin/env python3
"""Live microphone -> utterance segmentation -> warm SolidCraft voice session.

Captures macOS AVFoundation PCM through ffmpeg. The existing session transcribes
completed utterances; this is continuous capture, not streaming transcription.
"""
import argparse
import collections
import json
import math
import os
from pathlib import Path
import queue
import subprocess
import sys
import tempfile
import threading
import time
import wave

import numpy as np

RATE=16000
FRAME_MS=20
SAMPLES=RATE*FRAME_MS//1000

class Segmenter:
    def __init__(self, threshold=0.015, onset_ms=80, silence_ms=600, preroll_ms=240, max_ms=15000):
        if not (math.isfinite(threshold) and 0 < threshold < 1): raise ValueError('threshold must be between 0 and 1')
        if min(onset_ms,silence_ms,max_ms) < FRAME_MS or preroll_ms < 0: raise ValueError('invalid segment durations')
        self.threshold=threshold
        self.onset=max(1,math.ceil(onset_ms/FRAME_MS))
        self.silence=max(1,math.ceil(silence_ms/FRAME_MS))
        self.maxframes=max(1,math.ceil(max_ms/FRAME_MS))
        self.pre=collections.deque(maxlen=max(self.onset,math.ceil(preroll_ms/FRAME_MS)))
        self.run=0; self.quiet=0; self.frames=None
    def push(self, pcm):
        if len(pcm)!=SAMPLES*2: raise ValueError('expected exactly one 20 ms PCM16 frame')
        samples=np.frombuffer(pcm,dtype='<i2').astype(np.float32)/32768
        voiced=float(np.sqrt(np.mean(samples*samples))) >= self.threshold
        if self.frames is None:
            self.pre.append(pcm); self.run=self.run+1 if voiced else 0
            if self.run>=self.onset:
                self.frames=list(self.pre); self.pre.clear(); self.quiet=0; self.run=0
            return None
        self.frames.append(pcm); self.quiet=0 if voiced else self.quiet+1
        if self.quiet>=self.silence or len(self.frames)>=self.maxframes:
            result=b''.join(self.frames); self.frames=None; self.quiet=0; self.run=0; self.pre.clear()
            return result
        return None

def wav_file(pcm, path):
    with wave.open(str(path),'wb') as f:
        f.setnchannels(1);f.setsampwidth(2);f.setframerate(RATE);f.writeframes(pcm)

def consume_frames(stream, segmenter, deliver):
    pending=bytearray()
    while True:
        chunk=stream.read(SAMPLES*2-len(pending))
        if not chunk: return
        pending.extend(chunk)
        if len(pending)==SAMPLES*2:
            segment=segmenter.push(bytes(pending));pending.clear()
            if segment is not None:deliver(segment)

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--python',default=sys.executable);p.add_argument('--session',required=True)
    p.add_argument('--model',required=True);p.add_argument('--cli',required=True)
    target=p.add_mutually_exclusive_group(required=True);target.add_argument('--design');target.add_argument('--connect')
    p.add_argument('--ffmpeg',default='ffmpeg',help='capture executable')
    p.add_argument('--device',default=':0',help='AVFoundation input, default :0; use ffmpeg device listing to select')
    p.add_argument('--threshold',type=float,default=0.015);p.add_argument('--silence-ms',type=int,default=600)
    p.add_argument('--load-node');p.add_argument('--diameter-parameter');a=p.parse_args()
    segmenter=Segmenter(threshold=a.threshold,silence_ms=a.silence_ms)
    cmd=[a.python,a.session,'--model',a.model,'--cli',a.cli]
    cmd += ['--connect',a.connect] if a.connect else ['--design',a.design]
    for option,value in [('--load-node',a.load_node),('--diameter-parameter',a.diameter_parameter)]:
        if value:cmd.extend([option,value])
    session=subprocess.Popen(cmd,stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
    capture=None
    try:
        first=session.stdout.readline()
        if not first: raise RuntimeError('voice session exited before ready')
        ready=json.loads(first);print(json.dumps({'event':'session','data':ready}),flush=True)
        if ready.get('status')!='ready':raise RuntimeError('voice session not ready')
        capture=subprocess.Popen([a.ffmpeg,'-hide_banner','-loglevel','error','-f','avfoundation','-i',a.device,'-ac','1','-ar',str(RATE),'-f','s16le','pipe:1'],stdout=subprocess.PIPE)
        segments=queue.Queue(maxsize=4);sentinel=object()
        def read():
            def deliver(segment):
                item=(segment,time.monotonic())
                try:segments.put_nowait(item)
                except queue.Full:print(json.dumps({'event':'utterance_dropped','reason':'processing queue full'}),flush=True)
            try: consume_frames(capture.stdout,segmenter,deliver)
            finally:segments.put(sentinel)
        thread=threading.Thread(target=read,daemon=True);thread.start()
        with tempfile.TemporaryDirectory(prefix='solidcraft-mic-') as d:
            i=0
            while True:
                item=segments.get()
                if item is sentinel:break
                pcm,ended=item;i+=1;path=Path(d)/f'utterance-{i}.wav';wav_file(pcm,path)
                session.stdin.write(json.dumps({'audio':str(path)})+'\n');session.stdin.flush()
                line=session.stdout.readline()
                if not line:raise RuntimeError('voice session exited; inspect document before retry')
                result=json.loads(line);path.unlink(missing_ok=True)
                print(json.dumps({'event':'utterance_result','utterance':i,'audio_seconds':len(pcm)/(2*RATE),
                    'after_segmentation_ms':(time.monotonic()-ended)*1000,'result':result}),flush=True)
                if result.get('status') in ('unknown','committed_not_saved'):break
        if capture.poll() not in (None,0):raise RuntimeError('microphone capture failed; select an available audio device')
    finally:
        if capture and capture.poll() is None:capture.terminate();capture.wait(timeout=5)
        if session.poll() is None:
            session.stdin.close()
            try:session.wait(timeout=5)
            except subprocess.TimeoutExpired:session.terminate();session.wait(timeout=5)
if __name__=='__main__':
    try:main()
    except KeyboardInterrupt:pass
