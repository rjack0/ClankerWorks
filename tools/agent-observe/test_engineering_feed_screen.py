import unittest
from engineering_feed_screen import screen
class ScreenTests(unittest.TestCase):
 def setUp(self):
  self.snap={'parameters':{'nail_count':80,'nail_remaining':40,'nail_pitch':4.0}}
  self.spec={'preload_n':8.,'rate_n_per_mm':.02,'fixed_drag_n':1.,'drag_per_nail_n':.02,'safety_factor':2.,'max_force_n':20.}
 def test_formula(self):
  r=screen(self.snap,self.spec);self.assertEqual(r['status'],'conditional_pass');self.assertEqual(r['states_checked'],80);self.assertAlmostEqual(r['current']['spring_force_n'],11.12);self.assertAlmostEqual(r['current']['ideal_spring_work_to_next_nail_j'],(11.12+11.04)*.004/2)
 def test_insufficient_and_overload(self):
  x={**self.spec,'fixed_drag_n':20};self.assertEqual(screen(self.snap,x)['status'],'fail')
  x={**self.spec,'max_force_n':5};self.assertFalse(screen(self.snap,x)['maximum_spring_force']['force_limit_pass'])
 def test_empty(self):
  self.snap['parameters']['nail_remaining']=0;self.assertIsNone(screen(self.snap,self.spec)['current'])
 def test_bad_inputs(self):
  for key,value in [('rate_n_per_mm',float('nan')),('preload_n',-1),('safety_factor',.5)]:
   with self.assertRaises(ValueError):screen(self.snap,{**self.spec,key:value})
  self.snap['parameters']['nail_count']=2.5
  with self.assertRaises(ValueError):screen(self.snap,self.spec)
if __name__=='__main__':unittest.main()
