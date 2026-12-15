#!/usr/bin/env python3
"""Exercise a native involute gear bore edit, identity changes and saved geometry."""
import argparse
import json
import math
from pathlib import Path
import subprocess
import tempfile
import time


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cli', required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='solidcraft-gear-') as directory:
        folder = Path(directory)
        def execute(commands, name, extra=()):
            script, result = folder / f'{name}.json', folder / f'{name}-result.json'
            script.write_text(json.dumps({'commands': commands}))
            started = time.perf_counter()
            proc = subprocess.run([args.cli,'run',str(script),'--results','--json-out',str(result),*extra], capture_output=True, text=True, timeout=90)
            if proc.returncode: raise RuntimeError(proc.stderr)
            return json.loads(result.read_text()), (time.perf_counter()-started)*1000
        def cmd(identifier, **params): return {'command':identifier,'params':params}
        def bore(faces):
            cylinders = [face['cylinder'] for face in faces['faces'] if face.get('cylinder')]
            assert len(cylinders) == 1, cylinders
            return cylinders[0]
        model = folder / 'gear.sc'
        results, elapsed = execute([
            cmd('gear.insert',name='DriveGear',module=2,teeth=30,face_width=10,bore_diameter=25,flank_points=3),
            cmd('document.inspect'), cmd('model.faces',body='Body1'),
            cmd('gear.edit',component='DriveGear',bore_diameter=26),
            cmd('document.inspect'), cmd('model.faces',body='Body2')], 'build', ['--save',str(model)])
        initial, initial_doc, initial_faces, edited, edited_doc, edited_faces = results
        assert initial['component'] == edited['component'] and initial['occurrence'] == edited['occurrence']
        assert initial['pitch_diameter'] == edited['pitch_diameter'] == 60
        first, second = bore(initial_faces), bore(edited_faces)
        assert math.isclose(first['radius'],12.5,abs_tol=1e-6) and math.isclose(second['radius'],13,abs_tol=1e-6)
        assert first['axis'] == second['axis'] == [0,0,1]
        before, after = initial_doc['bodies'][0], edited_doc['bodies'][0]
        assert before['feature'] != after['feature'] and before['name'] != after['name']
        reopened, reopen_ms = execute([cmd('document.inspect'),cmd('model.faces',body=after['name'])], 'reopen', ['--in',str(model)])
        assert reopened[0]['bodies'][0]['feature'] == after['feature']
        assert math.isclose(bore(reopened[1])['radius'],13,abs_tol=1e-6)
        print(json.dumps({'status':'pass','component':initial['component'],'occurrence':initial['occurrence'],
            'body_before':before,'body_after':after,'bore_before_mm':first['radius']*2,'bore_after_mm':second['radius']*2,
            'pitch_diameter_mm':60,'build_edit_save_ms':elapsed,'reopen_check_ms':reopen_ms,
            'limits':'polyline involute approximation; no tooth contact, loading, fatigue, fit or coupled shaft transaction'},indent=2))


if __name__ == '__main__': main()
