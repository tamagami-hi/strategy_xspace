import json,glob,collections
F=[json.load(open(f)) for f in sorted(glob.glob('facts_out/*.json')) if __import__('os').path.getsize(f)>0]
print(len(F))
tot=lambda k:collections.Counter()
for key in ('cvf','sc','som','meth','legs','ratio','adj','alen'):
    c=collections.Counter()
    for f in F:
        for k,v in f[key].items(): c[k]+=v
    print(key,dict(c))
P={}
for f in F:
    for t,c in f['pat'].items():
        for k,v in c.items(): P.setdefault(t,collections.Counter())[k]+=v
for t in P: print('pat',t,dict(P[t]))
print('inter',collections.Counter(tuple(f['inter']) for f in F))
print('dups',[f['name'] for f in F if f['dups']], 'tierodd',[(f['name'],f['tierodd']) for f in F if f['tierodd']][:5])
print('oddn',[(f['name'],{k:v for k,v in f['n'].items() if 'odd' in k or 'not' in k or '!=' in k or 'other' in k}) for f in F if any('odd' in k or 'not' in k or '!=' in k or 'other' in k for k in f['n'])][:5])
print('pdefs',len({json.dumps(f['pdefs']) for f in F}))
diff=[(f['name'],sorted(set(f['expiring'])^set(f['split']))[:6],len(set(f['expiring'])^set(f['split'])),len(f['expiring'])) for f in F if f['expiring']!=f['split']]
print('split != expiring',len(diff)); 
for d in diff[:40]: print(d)
print('spread on day',[(f['name'],len(f['spread_on_day']),f['spread_on_day'][:4]) for f in F if f['spread_on_day']][:12])
E=collections.defaultdict(set)
for f in F:
    if f['expiring']: E[f['head']['date']].add((f['name'].split('.')[-3],len(f['expiring']),len(f['split'])))
for d in sorted(E): print(d,sorted(E[d]))
print('n opt',min(f['n']['opt'] for f in F),max(f['n']['opt'] for f in F),'cc',min(f['n']['cc'] for f in F),max(f['n']['cc'] for f in F),'fut',min(f['n']['fut'] for f in F),max(f['n']['fut'] for f in F))
print('no sensex',[f['name'] for f in F if not f['sensex']])
