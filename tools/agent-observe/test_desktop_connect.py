import os,sys,unittest
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'agent-observe'))
from engineering_intent_bridge import Bridge

FAKE=str(Path(__file__).with_name('fake_cli.py').resolve())
class ConnectionTests(unittest.TestCase):
 def setUp(self):os.environ.pop('FAKE_SOLID_MODE',None);os.environ.pop('FAKE_SOLID_ACTIVE',None)
 def tearDown(self):os.environ.pop('FAKE_SOLID_MODE',None);os.environ.pop('FAKE_SOLID_ACTIVE',None)
 def test_connect_pins_app_and_inspects_visible_document(self):
  b=Bridge(FAKE,None,None,None,connect='127.0.0.1:7878')
  try:
   info=b.act({'action':'session_info'});self.assertEqual(info['mode'],'app');self.assertEqual(info['document'],'desktop-document');self.assertTrue(info['visible_match'])
   self.assertEqual(b.act({'action':'inspect'})['bodies'],[])
  finally:b.close()
 def test_unexpected_headless_server_is_refused(self):
  os.environ['FAKE_SOLID_MODE']='headless'
  with self.assertRaisesRegex(RuntimeError,'did not reach an application'):Bridge(FAKE,None,None,None,connect='127.0.0.1:7878')
 def test_wrong_visible_tab_is_refused(self):
  os.environ['FAKE_SOLID_ACTIVE']='other-document'
  b=Bridge(FAKE,None,None,None,connect='127.0.0.1:7878')
  try:
   self.assertFalse(b.act({'action':'session_info'})['visible_match'])
   with self.assertRaisesRegex(RuntimeError,'not the visible'):b.act({'action':'inspect'})
  finally:b.close()
 def test_design_file_and_desktop_are_not_combined(self):
  with self.assertRaises(ValueError):Bridge(FAKE,'/tmp/design.sc',None,None,connect='127.0.0.1:7878')
 def test_empty_desktop_address_does_not_fallback(self):
  with self.assertRaises(ValueError):Bridge(FAKE,None,None,None,connect='')
if __name__=='__main__':unittest.main()
