"""Three-way merge of a JSON object by key: unisci_json.py <path> <base-ref> <ours-ref> <theirs-ref> [indent]"""
import json, subprocess, sys
path, base_ref, ours_ref, theirs_ref = sys.argv[1:5]
show = lambda ref: json.loads(subprocess.run(['git', 'show', f'{ref}:{path}'], capture_output=True, text=True, check=True).stdout)
base, ours, theirs = show(base_ref), show(ours_ref), show(theirs_ref)
out = dict(ours)
for k, v in theirs.items():
    if base.get(k) != v:                      # theirs changed or added it
        if k in ours and ours[k] != base.get(k) and ours[k] != v:
            sys.exit(f'both sides changed {k}')
        out[k] = v
raw = subprocess.run(['git', 'show', f'{base_ref}:{path}'], capture_output=True, text=True).stdout.split('\n')[1]
indent = len(raw) - len(raw.lstrip())
open(path, 'w').write(json.dumps(out, ensure_ascii=False, indent=indent) + '\n')
print(path, len(base), len(ours), len(theirs), '->', len(out))
