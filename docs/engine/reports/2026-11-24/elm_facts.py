import gzip,glob,re,collections,datetime as dt,csv,os
M={m:i+1 for i,m in enumerate('JAN FEB MAR APR MAY JUN JUL AUG SEP OCT NOV DEC'.split())}
def day(f): 
    s=re.search(r'(\d{8})\.csv',f).group(1); return dt.date(int(s[4:]),int(s[2:4]),int(s[:2]))
def exp(s):
    d,m,y=s.split('-'); return dt.date(int(y),M[m.upper()],int(d))
days=sorted({day(f) for f in os.listdir('.') if f.startswith('F_AEL')})
aels={day(f):f for f in os.listdir('.') if f.startswith('ael_')}
fs={day(f):f for f in os.listdir('.') if f.startswith('F_AEL')}
print(len(aels),len(fs),sorted(set(aels)-set(fs)))
col6=collections.Counter(); insts=collections.Counter(); ncols=collections.Counter(); rates=collections.Counter(); dup=0; hdr=collections.Counter()
expiry=[];stockexp=[];mismatch=0;checked=0
for d in days:
    raw=gzip.open(fs[d]).read().decode()
    lines=raw.split('\r\n') if '\r\n' in raw else raw.split('\n')
    lines=[l for l in lines if l]
    seen={}
    for l in lines:
        c=l.split(','); ncols[len(c)]+=1
        if len(c)!=7: print(d,l); continue
        col6[c[5]]+=1; insts[c[0]]+=1
        k=(c[0],c[1],c[2],c[3],c[4])
        if k in seen: dup+=1; print('dup',d,k,seen[k],c[6])
        seen[k]=c[6]
    a=list(csv.reader(open(aels[d]))) if d in aels else []
    hdr[a[0][4] if a else None]+=1
    A={(r[1],r[2]):(r[3],r[4],r[5]) for r in a[1:]}
    # compare stock futures & options
    for k,v in seen.items():
        if k[0] in('FUTSTK','OPTSTK'):
            checked+=1
            o=A.get((k[1],'OTH')); t=A.get((k[1],'OTM'))
            opts={float(x[2]) for x in (o,t) if x}
            if float(v) not in opts or (k[0]=='FUTSTK' and (o is None or float(o[2])!=float(v))):
                mismatch+=1
                if mismatch<10: print('mismatch',d,k,v,o,t)
    per=collections.defaultdict(collections.Counter)
    for k,v in seen.items():
        if exp(k[2])==d and k[0] in('OPTIDX','FUTIDX'): per[(k[1],k[0])][v]+=1
        if exp(k[2])==d and k[0] in('OPTSTK','FUTSTK'): per[('STK',k[0])][v]+=1
        if exp(k[2])<d: print('expired row',d,k); 
    if per: print(d,{k:dict(v) for k,v in per.items()})
print(ncols,col6,insts,'dups',dup,'mismatch',mismatch,'of',checked)
print(list(hdr)[:3],len(hdr))
bad=[(d,h) for d,f in aels.items() for h in [next(csv.reader(open(f)))[4]] if d.strftime('%d-%b-%Y') not in h]
print('header date mismatch',bad)
