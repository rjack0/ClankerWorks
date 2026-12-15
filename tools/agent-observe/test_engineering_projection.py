import unittest
from engineering_projection import project,ProjectionError,expression_tree
class Tests(unittest.TestCase):
 def setUp(self):
  self.rows={'L':{'uses':[],'expression':'50.8 mm','unit':'mm'},'m':{'uses':[],'expression':'8 mm','unit':'mm'},'stroke':{'uses':['L','m'],'expression':'L + m','unit':'mm'},'cylinder':{'uses':['stroke'],'expression':'stroke + 28 mm','unit':'mm'}}
  self.values={'L':{'value':88.9,'unit':'mm'},'m':{'value':8.,'unit':'mm'},'stroke':{'value':58.8,'unit':'mm'},'cylinder':{'value':86.8,'unit':'mm'}}
 def test_multi_level_projection(self):self.assertAlmostEqual(project('cylinder',self.rows,self.values,{'L'})['value'],124.9)
 def test_unaffected_uses_native_value(self):self.assertEqual(project('cylinder',self.rows,self.values,set())['value'],86.8)
 def test_units_division(self):
  self.rows['half']={'uses':['L'],'expression':'L / 2','unit':'mm'};self.values['half']={'value':25.4,'unit':'mm'}
  self.assertAlmostEqual(project('half',self.rows,self.values,{'L'})['value'],44.45)
 def test_rejects_unsupported_and_cycles(self):
  self.rows['cylinder']['expression']='sqrt(stroke)'
  with self.assertRaises(ProjectionError):project('cylinder',self.rows,self.values,{'L'})
  self.rows['cylinder']['uses']=['cylinder']
  with self.assertRaises(ProjectionError):project('cylinder',self.rows,self.values,{'L'})
 def test_rejects_calls_and_dimension_mismatch(self):
  for source in ['__import__("os")','L * L']:
   self.rows['stroke']['expression']=source
   with self.assertRaises(ProjectionError):project('stroke',self.rows,self.values,{'L'})
if __name__=='__main__':unittest.main()
