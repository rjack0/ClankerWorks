#!/usr/bin/env python3
"""Reproducible SolidCraft native-geometry experiment; not a spindle design."""
import json
import math
import os
import subprocess
import time
from pathlib import Path

CLI = Path(os.environ.get('SOLIDCRAFT_CLI', 'solidcraft-cli'))
ROOT = Path(__file__).parent
E = 210000.0  # N/mm²
L = 150.0  # mm
LIMIT = 0.005  # mm
RATIO = 0.5


def case(load):
    diameter = (64 * load * L**3 / (3 * math.pi * E * LIMIT * (1 - RATIO**4)))**0.25
    outer, inner = diameter / 2, diameter * RATIO / 2
    commands = [
        {'command': 'solid.cylinder', 'params': {'radius': outer, 'height': L, 'body_name': 'Shaft'}},
        {'command': 'solid.cylinder', 'params': {'radius': inner, 'height': L + 2, 'base': [0, 0, -1], 'operation': 'cut', 'targets': ['Shaft']}},
    ]
    start = time.perf_counter()
    result = subprocess.run([str(CLI), 'eval', '-'], input=json.dumps(commands), text=True, capture_output=True, check=True)
    elapsed = (time.perf_counter() - start) * 1000
    model = json.loads(result.stdout)
    expected_volume = math.pi * (outer**2 - inner**2) * L
    actual_volume = model['bodies'][0]['volume_mm3']
    error = abs(actual_volume - expected_volume)
    body = model['bodies'][0]
    bounds = body['bbox']
    expected_min = [-outer, -outer, 0.0]
    expected_max = [outer, outer, L]
    bbox_error = max(abs(a-b) for a,b in zip(bounds['min'] + bounds['max'], expected_min + expected_max))
    second_moment = math.pi * (diameter**4 - (2 * inner)**4) / 64
    calculated_deflection = load * L**3 / (3 * E * second_moment)
    if (model['body_count'] != 1 or not body['closed'] or error > 1e-4
            or bbox_error > 1e-5 or abs(calculated_deflection - LIMIT) > 1e-10):
        raise RuntimeError(f'geometry or deflection check failed: {model}')
    return {'load_n': load, 'diameter_mm': diameter, 'bore_diameter_mm': 2 * inner,
            'deflection_limit_mm': LIMIT, 'expected_volume_mm3': expected_volume,
            'native_volume_mm3': actual_volume, 'absolute_volume_error_mm3': error,
            'bbox_max_error_mm': bbox_error, 'recomputed_deflection_mm': calculated_deflection,
            'wall_ms_including_process_start': elapsed, 'native_commands': commands,
            'unverified': ['bearing behavior', 'fatigue', 'thermal', 'dynamics', 'manufacturing', 'loaded runtime source identity']}


if __name__ == '__main__':
    result = {'fixture': 'hollow_cantilever_v1', 'model_limits': 'uniform ideal clamped cantilever, transverse end force',
              'cli': str(CLI), 'cases': [case(1000), case(2000)]}
    print(json.dumps(result, indent=2))
