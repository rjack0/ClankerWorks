#!/usr/bin/env python3
"""Run a new-document checked-edit, rollback and reopen test through the agent bridge."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--cli', required=True)
    ap.add_argument('--bridge', required=True)
    a = ap.parse_args()
    with tempfile.TemporaryDirectory(prefix='solidcraft-agent-') as folder:
        path = str(Path(folder) / 'checked-block.sc')
        def run(options, intents):
            p = subprocess.run(['python3', a.bridge, '--cli', a.cli, *options],
                input=''.join(json.dumps(v)+'\n' for v in intents), capture_output=True, text=True, timeout=60)
            if p.returncode: raise RuntimeError(p.stderr)
            return [json.loads(line) for line in p.stdout.splitlines()]
        box = {'command':'solid.box','params':{'length':10,'width':8,'height':4,'body_name':'Block'}}
        checks = [{'kind':'body_count','equals':1},
            {'kind':'body_volume','feature_id':1,'body_name':'Block','equals_mm3':320,'tolerance_mm3':0.0001},
            {'kind':'body_bounds','feature_id':1,'body_name':'Block','min_mm':[0,0,0],'max_mm':[10,8,4],'tolerance_mm':0.0001}]
        bad_box = {'command':'solid.box','params':{'length':1,'width':1,'height':1,'corner':[20,0,0]}}
        result = run(['--allow-path',folder], [
            {'action':'edit','commands':[box],'requirements':checks},
            {'action':'edit','commands':[bad_box],'requirements':[{'kind':'body_count','equals':99}]},
            {'action':'inspect'}, {'action':'save_as','path':path}])
        assert len(result) == 4 and result[0]['ok'] and result[0]['receipt']['status'] == 'committed', result
        assert not result[1]['ok'] and result[1]['receipt']['status'] == 'rolled_back', result
        assert len(result[2]['receipt']['bodies']) == 1 and result[3]['receipt']['status'] == 'saved', result
        reopened = run(['--design',path], [{'action':'inspect'}])
        assert len(reopened[0]['receipt']['bodies']) == 1 and reopened[0]['receipt']['bodies'][0]['name'] == 'Block', reopened
        print(json.dumps({'status':'pass','geometry_checks':3,'rollback':'pass','reopen':'pass'}))


if __name__ == '__main__': main()
