import unittest
import engineering_program as ep

class ProgramTests(unittest.TestCase):
    def check(self,left,right,tolerance={'value':1e-7,'unit':'mm'}):
        return {'version':1,'constraints':[{'id':'length','left':left,'right':right,'tolerance':tolerance}]}
    def test_units_and_refs(self):
        p=self.check({'ref':'x'},{'value':1,'unit':'in'})
        self.assertEqual(ep.evaluate(p,{'x':{'value':25.4,'unit':'mm'}})['status'],'pass')
        self.assertEqual(ep.evaluate(p,{'x':{'value':25.5,'unit':'mm'}})['status'],'fail')
    def test_arithmetic(self):
        p=self.check({'ref':'stroke'},{'op':'add','args':[{'ref':'nail'},{'value':8,'unit':'mm'}]})
        self.assertEqual(ep.evaluate(p,{'stroke':{'value':58.8,'unit':'mm'},'nail':{'value':50.8,'unit':'mm'}})['status'],'pass')
    def test_unknown_and_dimensions(self):
        p=self.check({'ref':'missing'},{'value':1,'unit':'in'})
        with self.assertRaises(ep.ProgramError):ep.evaluate(p,{})
        with self.assertRaises(ep.ProgramError):ep.evaluate(p,{'missing':{'value':1,'unit':'N'}})
    def test_reject_bad_values_and_expression(self):
        for v in (float('inf'),float('nan'),True):
            with self.assertRaises(ep.ProgramError):ep.evaluate(self.check({'value':v,'unit':'mm'},{'value':1,'unit':'mm'}),{})
        with self.assertRaises(ep.ProgramError):ep.evaluate(self.check({'op':'eval','args':['os.system(1)']},{'value':1,'unit':'mm'}),{})
    def test_duplicate_checks(self):
        p=self.check({'value':1,'unit':'mm'},{'value':1,'unit':'mm'});p['constraints'].append(p['constraints'][0])
        with self.assertRaises(ep.ProgramError):ep.evaluate(p,{})
if __name__=='__main__':unittest.main()
