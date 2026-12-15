"""Conditional turned-shaft plan derived from a freshly verified CAD revision.

Inputs are caller declarations, not measurements or supplier certifications. All
dimensions are millimetres. Missing values remain unknown; this is not CAM.
"""
import math


FIELDS = {
    'material': 'text', 'stock_diameter_mm': 'positive', 'stock_length_mm': 'positive',
    'radial_allowance_mm': 'nonnegative', 'facing_allowance_mm': 'nonnegative',
    'grip_length_mm': 'positive', 'machine_max_diameter_mm': 'positive',
    'machine_max_workpiece_length_mm': 'positive', 'od_tolerance_mm': 'positive',
    'length_tolerance_mm': 'positive', 'bore_tolerance_mm': 'positive',
    'inspection_uncertainty_mm': 'positive', 'turning_tooling': 'bool',
    'boring_tooling': 'bool', 'workholding': 'bool',
}


def validate_spec(spec):
    if not isinstance(spec, dict) or set(spec) != set(FIELDS):
        raise ValueError('manufacturing spec must contain exactly the documented fields; use null for unknown')
    for name, kind in FIELDS.items():
        value = spec[name]
        if value is None:
            continue
        if kind == 'text':
            if not isinstance(value, str) or not value.strip() or len(value) > 256:
                raise ValueError('invalid material')
        elif kind == 'bool':
            if type(value) is not bool:
                raise ValueError(name + ' must be boolean or null')
        else:
            if type(value) not in (int, float):
                raise ValueError(name + ' must be a finite number or null')
            try:
                valid = math.isfinite(value) and (value > 0 if kind == 'positive' else value >= 0)
            except OverflowError:
                valid = False
            if not valid:
                raise ValueError('invalid ' + name)


def plan(receipt, spec):
    validate_spec(spec)
    if not isinstance(receipt, dict) or receipt.get('status') != 'pass':
        raise ValueError('fresh passing shaft verification required')
    req = receipt.get('manufacturing_requirements', {})
    if req.get('document_revision') != receipt.get('revision') or not isinstance(receipt.get('document'), str):
        raise ValueError('manufacturing dimensions must match verified document revision')
    inspection = req.get('inspection', {})
    od, length, bore = (inspection.get(k) for k in ('outside_diameter_nominal_mm', 'length_nominal_mm', 'bore_diameter_nominal_mm'))
    for value in (od, length, bore):
        if type(value) not in (int, float) or not math.isfinite(value) or value < 0:
            raise ValueError('invalid verified dimensions')
    if od <= 0 or length <= 0 or bore >= od:
        raise ValueError('invalid shaft envelope')
    checks = []
    def check(name, inputs, predicate, detail):
        present = all(v is not None for v in inputs)
        checks.append({'id':name, 'status':('conditional_pass' if predicate(*inputs) else 'fail') if present else 'unknown', 'detail':detail})
    def declared(name, required=True):
        check(name, [spec[name]], lambda x: x is True if required else True, 'caller declaration; not independently verified')
    check('material_declared', [spec['material']], lambda x: bool(x.strip()), 'material identity only; properties not checked')
    check('stock_diameter', [spec['stock_diameter_mm'], spec['radial_allowance_mm'], spec['od_tolerance_mm']],
          lambda stock, allowance, tol: stock >= od + tol + 2*allowance, 'stock diameter >= maximum finished diameter + twice radial allowance')
    check('stock_length', [spec['stock_length_mm'], spec['facing_allowance_mm'], spec['grip_length_mm'], spec['length_tolerance_mm']],
          lambda stock, face, grip, tol: stock >= length + tol + face + grip, 'stock length >= maximum finished length + facing and grip allowances')
    check('machine_diameter_envelope', [spec['machine_max_diameter_mm'], spec['stock_diameter_mm']], lambda cap, stock: stock <= cap, 'declared machine diameter envelope includes stock')
    check('machine_length_envelope', [spec['machine_max_workpiece_length_mm'], spec['stock_length_mm']], lambda cap, stock: stock <= cap, 'declared machine length envelope includes stock')
    declared('turning_tooling'); declared('workholding')
    if bore > 0: declared('boring_tooling')
    for label, tolerance in [('od', 'od_tolerance_mm'), ('length', 'length_tolerance_mm')] + ([('bore','bore_tolerance_mm')] if bore > 0 else []):
        check(label+'_inspection_uncertainty', [spec['inspection_uncertainty_mm'],spec[tolerance]], lambda u,t: u <= t/2,
              'declared uncertainty <= half the symmetric tolerance; does not establish measurement validity')
    operations = ['cut round stock', 'grip stock', 'face to length', 'turn outside diameter']
    if bore > 0: operations += ['drill pilot', 'bore to diameter']
    operations += ['deburr', 'inspect dimensions']
    failures = [x['id'] for x in checks if x['status'] == 'fail']
    unknown = [x['id'] for x in checks if x['status'] == 'unknown']
    return {'status':'fail' if failures else 'unknown' if unknown else 'conditional_pass',
            'document':receipt['document'], 'revision':receipt['revision'], 'material':spec['material'],
            'nominal_mm':{'outside_diameter':od,'length':length,'bore_diameter':bore},
            'operations':operations, 'checks':checks, 'failed':failures, 'unknown':unknown,
            'not_checked':['material suitability','setup feasibility and cutting access','surface finish','machine accuracy','actual inspection','toolpath','physical manufacture'],
            'scope':'declared turned-blank feasibility only; not a released manufacturing plan'}
