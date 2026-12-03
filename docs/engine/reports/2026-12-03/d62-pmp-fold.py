import re, sys, collections
text = open(sys.argv[1]).read()
inclusive, leaf = collections.Counter(), collections.Counter()
stacks = 0
for block in re.split(r'^Thread ', text, flags=re.M)[1:]:
    frames = []
    for line in block.splitlines():
        m = re.match(r'#\d+\s+(?:0x[0-9a-f]+ in )?(.+?) \(', line)
        if m:
            name = re.sub(r'<[^<>]*>', '', m.group(1))
            name = re.sub(r'<[^<>]*>', '', name)
            name = re.sub(r'::h[0-9a-f]{16}$', '', name)
            frames.append(name)
    if not any('ssp_core' in f or 'ssp_app' in f for f in frames):
        continue
    if any('epoll' in f or 'futex' in f.lower() for f in frames[:2]):
        continue
    stacks += 1
    leaf[frames[0]] += 1
    for f in set(frames):
        inclusive[f] += 1
print("busy stacks", stacks)
print("-- leaf")
for f, n in leaf.most_common(int(sys.argv[2]) if len(sys.argv) > 2 else 25):
    print(f"{100*n/stacks:5.1f}% {f}")
print("-- inclusive")
for f, n in inclusive.most_common(int(sys.argv[3]) if len(sys.argv) > 3 else 60):
    print(f"{100*n/stacks:5.1f}% {f}")
