#!/usr/bin/env python3
"""Create an explicitly unverified capability declaration from a 629-instance reference extract.

The generated `factory` object can be supplied to the shaft assess_factory action. Equipment
identities are preserved but are not asserted available and are not mapped to process capabilities.
No machine envelope, performance, condition, ownership or provenance claim is inferred.
"""
import argparse
import hashlib
import json
from collections import Counter
from pathlib import Path


def build(reference, source_hash):
    instances = reference.get('instances')
    if not isinstance(instances, list) or len(instances) != 629:
        raise ValueError('expected exactly 629 reference instances')
    ids = [entry.get('Machine ID') for entry in instances]
    if set(ids) != {f'M{i:04}' for i in range(1, 630)} or len(set(ids)) != 629:
        raise ValueError('reference identities must be unique M0001 through M0629')
    counts = Counter(entry.get('Family ID') for entry in instances)
    declared = reference.get('reconciliation', {}).get('family_instance_counts')
    if dict(sorted(counts.items())) != declared:
        raise ValueError('per-family instance counts do not reconcile')
    required = ['round_stock', 'turning_machine', 'turning_tooling_and_workholding', 'dimensional_inspection']
    nodes = [{'id': f'equipment.{item}', 'supply': {'kind': 'unknown'}} for item in sorted(ids)]
    nodes += [{'id': item, 'supply': {'kind': 'unknown'}} for item in required]
    return {
        'schema_version': 1,
        'reference': {'source_sha256': source_hash, 'reference_workbook': reference.get('source'),
                      'equipment_count': len(ids), 'family_instance_counts': dict(sorted(counts.items())),
                      'equipment': [{'capability_node': f"equipment.{entry['Machine ID']}",
                                     'machine_id': entry['Machine ID'], 'family_id': entry['Family ID'],
                                     'family': entry.get('Family'), 'name_model': entry.get('Name/model')}
                                    for entry in sorted(instances, key=lambda row: row['Machine ID'])],
                      'limitation': 'Reference records and proposed machine descriptions are not proof of availability or manufacturing capabilities.'},
        'factory': {'nodes': nodes},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('reference', type=Path)
    parser.add_argument('--output', type=Path, required=True, help='new file; never overwrite')
    args = parser.parse_args()
    raw = args.reference.read_bytes()
    result = build(json.loads(raw), hashlib.sha256(raw).hexdigest())
    with args.output.open('x') as out:
        json.dump(result, out, indent=2, allow_nan=False)
        out.write('\n')
    print(json.dumps({'equipment_count': result['reference']['equipment_count'], 'factory_nodes': len(result['factory']['nodes']), 'all_declared_unknown': all(node['supply']['kind'] == 'unknown' for node in result['factory']['nodes'])}))


if __name__ == '__main__':
    main()
