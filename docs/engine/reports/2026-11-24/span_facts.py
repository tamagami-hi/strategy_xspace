import sys,json,re,collections,xml.etree.ElementTree as ET
src=sys.stdin.buffer
name=sys.argv[1]
out=dict(name=name); C=collections.Counter; pat={t:C() for t in('a','p_opt','p_fut','p_phy','d','k','val','priceScan')}
def shape(s):
    m=re.fullmatch(r'-?(\d+)(?:\.(\d+))?',s)
    if not m: return 'odd:'+s[:12]
    fr=m.group(2)
    return 'int' if fr is None else (len(fr),len(fr.rstrip('0')))
cvf=C();sc=C();som=C();meth=C();inter=[];tiers={};exp=collections.defaultdict(set);n=C();alen=C();spreadexp={};legs=C();dup=C();scans={};prio=0;ratio=C();adj=C();und={}
seen=set(); head={}; pairs=C(); pdefs=[]
for ev,el in ET.iterparse(src,events=('end',)):
    t=el.tag
    if t in('created','fileFormat') : head[t]=el.text
    elif t in('date','isSetl','setlQualifier') and t not in head: head[t]=el.text
    elif t=='phyPf':
        for p in el.findall('phy'):
            n['phy']+=1; pat['p_phy'][str(shape(p.findtext('p')))]+=1; und[el.findtext('pfCode')]=p.findtext('p'); cvf['phy '+p.findtext('cvf')]+=1; 
        el.clear()
    elif t=='futPf':
        for p in el.findall('fut'):
            n['fut']+=1; pat['p_fut'][str(shape(p.findtext('p')))]+=1; cvf['fut '+p.findtext('cvf')]+=1; exp[el.findtext('pfCode')].add(p.findtext('pe'))
            a=[x.text for x in p.findall('ra/a')]; alen[len(a)]+=1
            for x in a: pat['a'][str(shape(x))]+=1
            pat['d'][str(shape(p.findtext('ra/d')))]+=1; sc['fut '+p.findtext('sc')]+=1
            if p.findtext('pe')!=p.findtext('setlDate'): n['setl!=pe']+=1
        cvf['futPf '+el.findtext('cvf')]+=1
        el.clear()
    elif t=='oopPf':
        for s in el.findall('series'):
            n['series']+=1; cvf['ser '+s.findtext('cvf')]+=1; sc['ser '+s.findtext('sc')]+=1; exp[el.findtext('pfCode')].add(s.findtext('pe'))
            if s.findtext('pe')!=s.findtext('setlDate'): n['setl!=pe']+=1
            for o in s.findall('opt'):
                n['opt']+=1; key=(el.findtext('pfCode'),s.findtext('pe'),o.findtext('k'),o.findtext('o'))
                if key in seen: dup[str(key)]+=1
                seen.add(key)
                pat['p_opt'][str(shape(o.findtext('p')))]+=1; pat['k'][str(shape(o.findtext('k')))]+=1
                a=[x.text for x in o.findall('ra/a')]; alen[len(a)]+=1
                for x in a: pat['a'][str(shape(x))]+=1
                pat['d'][str(shape(o.findtext('ra/d')))]+=1
        cvf['oopPf '+el.findtext('cvf')]+=1
        el.clear()
    elif t=='scanPointDef':
        pdefs.append((el.findtext('priceScanDef/mult'),el.findtext('volScanDef/mult'),el.findtext('weight'))); el.clear()
    elif t=='ccDef':
        cc=el.findtext('cc'); n['cc']+=1
        tiers[cc]=[(a.findtext('tn'),a.findtext('sPe'),a.findtext('ePe')) for a in el.findall('scanTiers/tier')]
        for a in el.findall('somTiers/tier'): som[a.findtext('rate/val')]+=1
        for k in('cmbMeth','somMeth','spotMeth','wfprMeth','procMeth','riskExponent','capAnov','currency'): meth[k+' '+str(el.findtext(k))]+=1
        last=0; se=set()
        for s in el.findall('dSpread'):
            n['dSpread']+=1; meth['charge '+str(s.findtext('chargeMeth'))]+=1
            v=s.findtext('rate/val'); pat['val'][str(shape(v))]+=1
            L=s.findall('pLeg'); legs[len(L)]+=1
            for l in L:
                ratio[l.findtext('i')]+=1; se.add(l.findtext('pe'))
                if l.findtext('cc')!=cc: n['leg other cc']+=1
                if l.findtext('rs') not in('A','B'): n['rs odd']+=1
            if [l.findtext('rs') for l in L]!=['A','B']: n['rs order odd']+=1
            q=int(s.findtext('spread'))
            if q<=last: n['priority not rising']+=1
            last=q
            if len(s.findall('rate'))!=1: n['rates!=1']+=1
        spreadexp[cc]=sorted(se)
        for a in el.findall('adjRate'): adj[a.findtext('val')]+=1
        for p in el.findall('pfLink'): sc['link '+p.findtext('sc')]+=1; n['link '+p.findtext('pfType')]+=1
        for child in el:
            n['ccchild '+child.tag]+=0
        el.clear()
    elif t=='interSpreads':
        for s in el: inter.append(''.join((x.text or '').strip() for x in s.iter()))
day=head['date']
split=[c for c,t in tiers.items() if len(t)>1]
expiring=[c for c,e in exp.items() if day in e]
out.update(head=head,n=dict(n),pat={k:dict(v) for k,v in pat.items()},cvf=dict(cvf),sc=dict(sc),som=dict(som),meth=dict(meth),inter=inter,legs=dict(legs),ratio=dict(ratio),adj=dict(adj),alen=dict(alen),dups=len(dup),dupex=list(dup)[:3],split=sorted(split),expiring=sorted(expiring),
 tierodd=[(c,t) for c,t in tiers.items() if len(t)>2 or (len(t)==2 and not(t[0][1]==t[0][2]==day))][:5],
 spread_on_day=sorted(c for c,e in spreadexp.items() if day in e),
 pdefs=pdefs, nifty=und.get('NIFTY'), sensex=und.get('SENSEX'), chk=dict(min_exp=min(min(e) for e in exp.values())))
print(json.dumps(out))
