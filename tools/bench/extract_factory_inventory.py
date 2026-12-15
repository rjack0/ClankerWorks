#!/usr/bin/env python3
"""Extract and reconcile the supplied 629-instance reference workbook, read only."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import openpyxl


def rows(sheet, pattern):
    result = []
    iterator = sheet.iter_rows(values_only=True)
    next(iterator)
    headers = next(iterator)
    for values in iterator:
        if not values or not isinstance(values[0], str) or not re.fullmatch(pattern, values[0]):
            continue
        result.append({str(k): v for k, v in zip(headers, values) if k is not None})
    return result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('workbook', type=Path)
    p.add_argument('--output', type=Path, required=True, help='new JSON file, never overwritten')
    a = p.parse_args()
    digest = hashlib.sha256(a.workbook.read_bytes()).hexdigest()
    book = openpyxl.load_workbook(a.workbook, read_only=True, data_only=True)
    families = rows(book['08_Families629'], r'F\d{2}')
    instances = rows(book['09_Instances629'], r'M\d{4}')
    archetypes = rows(book['06_Archetypes34'], r'C\d{2}')
    bom = rows(book['07_BOM34'], r'C\d{2}')
    processes = rows(book['03_Process_Routes'], r'R\d{1,2}')
    expected = {row['Family ID']: row['Count'] for row in families}
    counts = Counter(row['Family ID'] for row in instances)
    ids = [row['Machine ID'] for row in instances]
    if len(families) != 22 or len(expected) != 22 or len(ids) != 629 or len(set(ids)) != 629:
        raise ValueError('family or instance counts/identities do not match reference')
    if set(ids) != {f'M{i:04}' for i in range(1,630)} or dict(counts) != expected:
        raise ValueError('instance numbering or per-family counts do not reconcile')
    if len(archetypes) != 34 or len({row['ID'] for row in archetypes}) != 34:
        raise ValueError('archetype count/identity mismatch')
    if len(bom) != 340 or len({row['BOM item'] for row in bom}) != 340:
        raise ValueError('reference BOM count/identity mismatch')
    data = {'schema_version':1, 'source':{'filename':a.workbook.name,'sha256':digest,
            'description':'Reference workbook model; values, targets and process proposals are not independently validated.'},
            'reconciliation':{'family_count':len(families),'instance_count':len(instances),
             'archetype_count':len(archetypes),'bom_rows':len(bom),'process_routes':len(processes),'family_instance_counts':dict(sorted(counts.items()))},
            'families':families,'instances':instances,'archetypes':archetypes,'bom':bom,'process_routes':processes}
    with a.output.open('x') as f: json.dump(data, f, indent=2, allow_nan=False, default=str); f.write('\n')
    print(json.dumps(data['reconciliation'], sort_keys=True))


if __name__ == '__main__': main()
