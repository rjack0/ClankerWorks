#!/usr/bin/env python3
"""Summarize Cargo metadata dependency structure; this is not a build timing report."""
import argparse
import json
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('metadata')
    parser.add_argument('--root',default='solidcraft-cli')
    parser.add_argument('--metadata-platform',help='Platform passed to cargo metadata --filter-platform, if any')
    args=parser.parse_args()
    data=json.loads(Path(args.metadata).read_text())
    names={p['id']:p['name'] for p in data['packages']}
    roots=[p['id'] for p in data['packages'] if p['name']==args.root]
    if len(roots)!=1: raise ValueError(f'expected one root, got {len(roots)}')
    graph={}
    for node in data['resolve']['nodes']:
        graph[node['id']]=sorted({d['pkg'] for d in node['deps']
            if any(k.get('kind') in (None,'build') for k in d['dep_kinds'])})
    visiting=set(); memo={}; cycles=[]
    def longest(node):
        if node in memo: return memo[node]
        if node in visiting:
            cycles.append(names[node]); return []
        visiting.add(node)
        branches=[longest(n) for n in graph.get(node,[])]
        visiting.remove(node)
        memo[node]=[node]+max(branches,key=len,default=[])
        return memo[node]
    chain=longest(roots[0]); reachable=set(); todo=[roots[0]]
    while todo:
        node=todo.pop()
        if node in reachable: continue
        reachable.add(node);todo.extend(graph.get(node,[]))
    print(json.dumps({'root':args.root,'metadata_platform':args.metadata_platform,'reachable_package_count':len(reachable),'longest_package_chain_count':len(chain),
        'longest_chain':[names[x] for x in chain], 'cycle_nodes_encountered':sorted(set(cycles)),
        'scope':'Cargo metadata package graph including build dependencies; excludes dev-only edges; target filtering is as supplied by cargo metadata; cycles make chain length an estimate; not the actual compile critical path or timing'},indent=2))


if __name__ == '__main__': main()
