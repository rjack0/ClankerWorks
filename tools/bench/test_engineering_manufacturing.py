import copy
import unittest
from engineering_manufacturing import FIELDS, plan


class PlanningTests(unittest.TestCase):
    def setUp(self):
        self.receipt={'status':'pass','document':'d','revision':4,'manufacturing_requirements':{'document_revision':4,
            'inspection':{'outside_diameter_nominal_mm':20,'length_nominal_mm':100,'bore_diameter_nominal_mm':8}}}
        self.spec={'material':'steel','stock_diameter_mm':24,'stock_length_mm':130,'radial_allowance_mm':1,
            'facing_allowance_mm':2,'grip_length_mm':20,'machine_max_diameter_mm':50,
            'machine_max_workpiece_length_mm':200,'od_tolerance_mm':0.1,'length_tolerance_mm':0.2,
            'bore_tolerance_mm':0.1,'inspection_uncertainty_mm':0.02,'turning_tooling':True,
            'boring_tooling':True,'workholding':True}
    def test_conditional_plan_and_revision(self):
        out=plan(self.receipt,self.spec)
        self.assertEqual(out['status'],'conditional_pass');self.assertEqual(out['revision'],4)
        self.assertIn('bore to diameter',out['operations']);self.assertEqual(out['unknown'],[])
    def test_missing_and_inadequate_capabilities(self):
        self.spec['boring_tooling']=None; self.spec['stock_diameter_mm']=21
        self.spec['inspection_uncertainty_mm']=0.06
        out=plan(self.receipt,self.spec)
        self.assertEqual(out['status'],'fail');self.assertIn('stock_diameter',out['failed'])
        self.assertIn('od_inspection_uncertainty',out['failed']);self.assertIn('boring_tooling',out['unknown'])
        self.spec['stock_diameter_mm']=24;self.spec['inspection_uncertainty_mm']=0.02
        self.assertEqual(plan(self.receipt,self.spec)['status'],'unknown')
    def test_changes_in_verified_geometry_change_plan(self):
        self.receipt['manufacturing_requirements']['inspection']['outside_diameter_nominal_mm']=23
        self.assertIn('stock_diameter',plan(self.receipt,self.spec)['failed'])
    def test_refuses_stale_or_failed_verification_and_bad_spec(self):
        for mutation in ('stale','failed','nan','extra'):
            receipt=copy.deepcopy(self.receipt);spec=copy.deepcopy(self.spec)
            if mutation=='stale': receipt['manufacturing_requirements']['document_revision']=3
            if mutation=='failed': receipt['status']='fail'
            if mutation=='nan': spec['stock_diameter_mm']=float('nan')
            if mutation=='extra': spec['extra']=1
            with self.subTest(mutation=mutation),self.assertRaises(ValueError):plan(receipt,spec)
    def test_solid_shaft_does_not_require_boring(self):
        self.receipt['manufacturing_requirements']['inspection']['bore_diameter_nominal_mm']=0
        self.spec['boring_tooling']=None;self.spec['bore_tolerance_mm']=None
        out=plan(self.receipt,self.spec)
        self.assertEqual(out['status'],'conditional_pass');self.assertNotIn('bore to diameter',out['operations'])


if __name__=='__main__': unittest.main()
