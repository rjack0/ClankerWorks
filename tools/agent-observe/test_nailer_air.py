import math
import unittest
from nailer_air import ideal_expansion

class DriveTests(unittest.TestCase):
    def calculate(self,**updates):
        data={'bore_mm':40.,'stroke_mm':96.9,'gauge_pa':700000.,'ambient_pa':101325.,
              'initial_volume_cm3':500.,'gamma':1.4,'resisting_force_n':100.}
        data.update(updates);return ideal_expansion(**data)
    def test_independent_simpson_integration(self):
        for gamma in (1.,1.0000001,1.4,1.67):
            r=self.calculate(gamma=gamma)
            area=math.pi*.04**2/4;p0=801325.;v0=.0005;pa=101325.;travel=r['actual_travel_mm']/1000
            n=10000;dx=travel/n
            def force(x):return (p0*(v0/(v0+area*x))**gamma-pa)*area-100
            independent=dx/3*(force(0)+force(travel)+4*sum(force((2*i-1)*dx) for i in range(1,n//2+1))+2*sum(force(2*i*dx) for i in range(1,n//2)))
            self.assertAlmostEqual(r['net_work_after_constant_resistance_j'],independent,places=8)
    def test_stall_and_resistance(self):
        self.assertFalse(self.calculate(gauge_pa=0)['full_stroke_under_assumed_resistance'])
        r=self.calculate(gauge_pa=10000,resisting_force_n=0)
        self.assertLess(r['actual_travel_mm'],96.9);self.assertGreater(r['actual_travel_mm'],0)
        self.assertAlmostEqual(r['end_absolute_pressure_pa'],101325,places=6)
        self.assertGreater(self.calculate(resisting_force_n=0)['net_work_after_constant_resistance_j'],self.calculate(resisting_force_n=300)['net_work_after_constant_resistance_j'])
    def test_bounds_and_work(self):
        r=self.calculate(required_work_j=1000);self.assertFalse(r['required_work_met_under_ideal_assumptions'])
        self.assertIsNone(self.calculate()['required_work_met_under_ideal_assumptions'])
        for kw in ({'bore_mm':0},{'stroke_mm':-1},{'gauge_pa':-1},{'gamma':0.9},{'ambient_pa':0},
                   {'initial_volume_cm3':0},{'resisting_force_n':-1},{'required_work_j':-1},{'stroke_mm':float('nan')},{'bore_mm':True}):
            with self.subTest(kw=kw),self.assertRaises(ValueError):self.calculate(**kw)
    def test_infinite_reservoir_limit(self):
        r=self.calculate(initial_volume_cm3=1e12,gamma=1.,resisting_force_n=0)
        expected=700000*math.pi*.04**2/4*.0969
        self.assertAlmostEqual(r['net_work_after_constant_resistance_j'],expected,places=5)

if __name__=='__main__':unittest.main()
