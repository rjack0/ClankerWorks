import unittest
from engineering_episode_templates import instantiate,TemplateError
class Tests(unittest.TestCase):
 def setUp(self):
  self.t={'version':1,'inputs':{'width':{'unit':'mm','default':20,'min':1,'max':100}},'commands':[{'command':'solid.box','params':{'length':{'input':'width'},'width':10,'height':5}}],'requirements':[{'kind':'body_count','equals':1}]}
 def test_unit_conversion(self):self.assertAlmostEqual(instantiate(self.t,{'width':{'value':1,'unit':'in'}})['commands'][0]['params']['length'],25.4)
 def test_refuses_bad_command(self):
  self.t['commands'][0]['command']='file.save_as'
  with self.assertRaises(TemplateError):instantiate(self.t,{})
 def test_refuses_out_of_range(self):
  with self.assertRaises(TemplateError):instantiate(self.t,{'width':{'value':101,'unit':'mm'}})
 def test_refuses_unknown_override(self):
  with self.assertRaises(TemplateError):instantiate(self.t,{'oops':{'value':2,'unit':'mm'}})
 def test_refuses_missing_check(self):
  self.t['requirements']=[]
  with self.assertRaises(TemplateError):instantiate(self.t,{})
if __name__=='__main__':unittest.main()
