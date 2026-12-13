#!/usr/bin/env python3
"""Count exact beat surfaces; optionally check the pre-compact language baseline.

Usage: python3 tools/explorer/count-patterns.py SNAPSHOT.json [--baseline BASELINE.json]
Input comes from `watad-explorer --export-json`. Recipe indices remain distinct
until original-letter exclusions have been checked. Surface deduplication comes last.
"""
import argparse
import hashlib
import itertools
import json
from pathlib import Path


def count(data):
    groups = []
    global_pairs, ordinary = set(), set()
    for meter in data['meters']:
        if not meter['used']:
            continue
        cache, local = {}, set()
        for group in meter['groups']:
            rules = group['rules']

            def words(half_id):
                key = (half_id, json.dumps(rules, sort_keys=True))
                if key not in cache:
                    half = meter['halves'][half_id]
                    out = set()
                    for choices in itertools.product(*(slot['choices'] for slot in half)):
                        def allowed(rule):
                            l, r = rule['left'], rule['right']
                            if l >= len(choices) or r >= len(choices):
                                return False
                            a, b = choices[l], choices[r]
                            x, y = rule['leftLetter'], rule['rightLetter']
                            return (0 < x <= a['letters'] and 0 < y <= b['letters']
                                    and not (x in a['deleted'] and y in b['deleted']))
                        # No half means no half-specific rules (mashṭur/manhuk).
                        if not half or all(allowed(rule) for rule in rules):
                            out.add(''.join(c['word'] for c in choices))
                    cache[key] = out
                return cache[key]

            pairs = {(s, a) for _, sid, aid in group['rows']
                     for s in words(sid) for a in words(aid)}
            canonical = ''.join(s + '|' + a + '\n' for s, a in sorted(pairs)).encode()
            groups.append({
                'meter_id': meter['id'], 'meter': meter['name'],
                'class': group['class'], 'context': group['context'],
                'initial_only': group['initial'], 'feet': group['feet'],
                'single': group['single'], 'patterns': len(pairs),
                'sha256': hashlib.sha256(canonical).hexdigest(),
            })
            local.update(pairs)
            if not group['initial']:
                ordinary.update(pairs)
        global_pairs.update(local)
        print(f"{meter['name']}: {len(local)}")
    return {'groups': groups, 'global': {
        'all': len(global_pairs), 'paired': sum(bool(a) for _, a in global_pairs),
        'single': sum(not a for _, a in global_pairs), 'ordinary': len(ordinary),
    }}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('snapshot', type=Path)
    parser.add_argument('--baseline', type=Path)
    args = parser.parse_args()
    result = count(json.loads(args.snapshot.read_text()))
    print(json.dumps(result['global']))
    if args.baseline:
        baseline = json.loads(args.baseline.read_text())
        key = lambda g: (g['meter_id'], g['class'], g['context'], g['initial_only'], g['feet'], g['single'])
        if result['global'] != baseline['global'] or sorted(result['groups'], key=key) != sorted(baseline['groups'], key=key):
            raise SystemExit('Language baseline mismatch: inspect per-group hashes and metadata')
        print(f"Baseline matched: {len(result['groups'])} semantic groups")


if __name__ == '__main__':
    main()
