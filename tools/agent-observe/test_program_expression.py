import unittest
from engineering_program import evaluate,ProgramError
class Tests(unittest.TestCase):
 def run_expr(self,expr,expected):
  p={'version':1,'constraints':[{'id':'check','left':expr,'right':{'value':expected,'unit':'mm'},'tolerance':{'value':1e-7,'unit':'mm'}}]}
  return evaluate(p,{'d':{'value':20,'unit':'mm'}})
 def test_multiply_and_divide(self):
  for expr in ({'op':'multiply','args':[{'ref':'d'},{'value':.5,'unit':'1'}]},{'op':'divide','args':[{'ref':'d'},{'value':2,'unit':'1'}]}):self.assertEqual(self.run_expr(expr,10)['status'],'pass')
 def test_forbidden_dimension_and_zero_divisor(self):
  for expr in ({'op':'multiply','args':[{'ref':'d'},{'ref':'d'}]},{'op':'divide','args':[{'ref':'d'},{'value':0,'unit':'1'}]}):
   with self.assertRaises(ProgramError):self.run_expr(expr,10)
if __name__=='__main__':unittest.main()
