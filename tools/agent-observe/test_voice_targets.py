"""Subprocess checks for explicit desktop selection without loading a real speech model."""
import json,os,subprocess,sys,tempfile,unittest
from pathlib import Path
ROOT=Path(__file__).resolve().parent

class VoiceTargetTests(unittest.TestCase):
 def run_session(self, extra, environment=None):
  with tempfile.TemporaryDirectory() as d:
   root=Path(d);(root/'torch.py').write_text('def set_num_threads(n): pass\n')
   (root/'whisper.py').write_text('def load_model(*args, **kwargs): return object()\n')
   (root/'model.pt').write_bytes(b'fixture')
   env=os.environ.copy();env['PYTHONPATH']=str(root)
   env.update(environment or {})
   return subprocess.run([sys.executable,str(ROOT/'engineering_voice_session.py'),'--model',str(root/'model.pt'),
     '--cli',str(ROOT/'fake_cli.py'),'--load-node','load','--diameter-parameter','shaft_od',*extra],
     input='',text=True,capture_output=True,env=env,timeout=20)
 def test_explicit_desktop_reports_visible_target(self):
  result=self.run_session(['--connect','127.0.0.1:7878'])
  self.assertEqual(result.returncode,0,result.stderr);ready=json.loads(result.stdout)
  self.assertEqual(ready['status'],'ready');self.assertTrue(ready['session']['visible_match'])
  self.assertEqual(ready['session']['document'],'desktop-document')
 def test_wrong_visible_tab_aborts(self):
  result=self.run_session(['--connect','127.0.0.1:7878'],{'FAKE_SOLID_ACTIVE':'other-document'})
  self.assertNotEqual(result.returncode,0);self.assertNotIn('"status": "ready"',result.stdout)
 def test_no_headless_fallback(self):
  result=self.run_session(['--connect','127.0.0.1:7878'],{'FAKE_SOLID_MODE':'headless'})
  self.assertNotEqual(result.returncode,0);self.assertIn('did not reach an application',result.stderr)
 def test_target_is_required_and_exclusive(self):
  for options in ([],['--design','/tmp/a.sc','--connect','127.0.0.1:7878']):
   result=self.run_session(options);self.assertNotEqual(result.returncode,0)
 def test_failed_interpretation_result_is_not_saved(self):
  with tempfile.TemporaryDirectory() as d:
   root=Path(d);(root/'torch.py').write_text('def set_num_threads(n): pass\n')
   (root/'whisper.py').write_text("class Network:\n def transcribe(self,*a,**k): return {'text':'set nail length'}\ndef load_model(*a,**k): return Network()\n")
   (root/'engineering_intent_bridge.py').write_text("class ToolError(Exception): pass\ndef parse_transcript(t): return {'action':'set_nail_length'}\nclass Bridge:\n def __init__(self,*a,**k): pass\n def close(self): pass\n def act(self,x):\n  if x['action']=='session_info': return {'mode':'headless'}\n  if x['action']=='transcript': return {'status':'not_executed','result':{'status':'rolled_back'}}\n  raise RuntimeError('unexpected save')\n")
   (root/'session.py').write_text((ROOT/'engineering_voice_session.py').read_text())
   (root/'model.pt').write_bytes(b'x');(root/'audio.wav').write_bytes(b'x')
   result=subprocess.run([sys.executable,str(root/'session.py'),'--model',str(root/'model.pt'),'--cli','none','--load-node','load','--diameter-parameter','od','--design','dummy'],input=json.dumps({'audio':str(root/'audio.wav')})+'\n',capture_output=True,text=True,timeout=20)
   self.assertEqual(result.returncode,0,result.stderr)
   replies=[json.loads(s) for s in result.stdout.splitlines()];self.assertEqual(replies[1]['status'],'not_executed')
   self.assertEqual(replies[1]['receipt']['status'],'rolled_back')

if __name__=='__main__':unittest.main()
