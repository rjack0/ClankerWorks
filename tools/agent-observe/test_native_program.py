import unittest
from engineering_native_program import compile_program,NativeProgramError
class Tests(unittest.TestCase):
 def setUp(self):
  self.rows=[{'name':'nail_L','unit':'mm','value':50.8,'source':'user','uses':[]},{'name':'margin','unit':'mm','value':8.,'source':'user','uses':[]},{'name':'stroke','unit':'mm','value':58.8,'source':'user','uses':['nail_L','margin']}]
  ref=lambda x:{'ref':x};self.r={'document':'doc','revision':3,'changes':[{'parameter':'nail_L','value':3.5,'unit':'in'}],'assertions':{'version':1,'constraints':[{'id':'stroke','left':ref('stroke'),'right':{'op':'add','args':[ref('nail_L'),ref('margin')]},'tolerance':{'value':.001,'unit':'mm'}}]}}
 def test_compilation(self):
  r=compile_program(self.r,self.rows);self.assertAlmostEqual(r['requirements'][1]['equals_mm'],96.9);self.assertEqual(r['commands'][0]['params']['expression'],'88.9 mm')
 def test_geometry_checks_preserved(self):
  self.r['geometry']=[{'kind':'body_count','equals':94}]
  r=compile_program(self.r,self.rows);self.assertEqual(r['requirements'][-1],{'kind':'body_count','equals':94})
 def test_geometry_expressions_follow_changes(self):
  self.r['geometry']=[{'kind':'body_bounds','feature_id':3,'body_name':'Cylinder','min_mm':[-23,-23,0],'max_mm':[23,23,{'expr':{'op':'add','args':[{'ref':'nail_L'},{'value':36,'unit':'mm'}]}}],'tolerance_mm':.001}]
  r=compile_program(self.r,self.rows);self.assertAlmostEqual(r['requirements'][-1]['max_mm'][2],124.9)
 def test_geometry_expression_rejects_stale_dependency(self):
  self.r['geometry']=[{'kind':'body_bounds','feature_id':3,'body_name':'Cylinder','min_mm':[0,0,0],'max_mm':[1,1,{'expr':{'ref':'stroke'}}],'tolerance_mm':.001}]
  with self.assertRaises(NativeProgramError):compile_program(self.r,self.rows)
 def test_geometry_expression_rejects_scalar(self):
  self.r['geometry']=[{'kind':'body_bounds','feature_id':3,'body_name':'Cylinder','min_mm':[0,0,0],'max_mm':[1,1,{'expr':{'value':1,'unit':'1'}}],'tolerance_mm':.001}]
  with self.assertRaises(NativeProgramError):compile_program(self.r,self.rows)
 def test_rejects_unknown_geometry_check(self):
  self.r['geometry']=[{'kind':'made_up'}]
  with self.assertRaises(NativeProgramError):compile_program(self.r,self.rows)
 def test_projects_dependent_geometry(self):
  self.rows[2]['expression']='nail_L + margin'
  self.rows.append({'name':'cylinder','unit':'mm','value':86.8,'source':'user','uses':['stroke'],'expression':'stroke + 28 mm'})
  self.r['geometry']=[{'kind':'body_bounds','feature_id':3,'body_name':'Cylinder','min_mm':[0,0,0],'max_mm':[1,1,{'expr':{'ref':'cylinder'}}],'tolerance_mm':.001}]
  self.assertAlmostEqual(compile_program(self.r,self.rows)['requirements'][-1]['max_mm'][2],124.9)
 def test_rejects_stale_rhs_dependency(self):
  self.r['assertions']['constraints'][0]['right']={'ref':'stroke'}
  with self.assertRaises(NativeProgramError):compile_program(self.r,self.rows)
 def test_rejects_invalid_unit(self):
  self.r['changes'][0]['unit']='N'
  with self.assertRaises(ValueError):compile_program(self.r,self.rows)
 def test_rejects_missing_dependency_metadata(self):
  self.rows[1].pop('uses')
  with self.assertRaises(NativeProgramError):compile_program(self.r,self.rows)
if __name__=='__main__':unittest.main()
