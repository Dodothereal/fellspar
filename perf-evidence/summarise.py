"""Generate pairwise differences without confusing same-named metrics/quality passes."""
import re, json, statistics, sys, pathlib, csv
d=pathlib.Path(sys.argv[1])
def read(k):
    vals={}
    occ={}
    for row in json.loads((d/f"{k}.json").read_text()):
        key=(row['name'],row['unit'])
        idx=occ.get(key,0); occ[key]=idx+1
        vals[(key[0],key[1],idx)]=float(row['value'])
    log=(d/f"{k}.log").read_text()
    for pat,name,unit in [(r'(\d+)  maximum resident set size','maximum resident set size','bytes'), (r'(\d+)  peak memory footprint','peak memory footprint','bytes'),(r'([\d.]+) real\s+[\d.]+ user','full suite wall time','s'),(r'real\s+([\d.]+) user','full suite user CPU','s'),(r'user\s+([\d.]+) sys','full suite sys CPU','s')]:
        m=re.search(pat,log)
        if m: vals[(name,unit,0)]=float(m.group(1))
    return vals
pairs=[(read("A"+str(i)),read("B"+str(i))) for i in range(1,5)]
w=csv.writer(sys.stdout);w.writerow(['metric','unit','occurrence','A_median','B_median','paired_pct_change_positive_means_B_is_numerically_higher','A1','B1','A2','B2','A3','B3','A4','B4'])
for key in pairs[0][0]:
    aa=[a[key] for a,b in pairs];bb=[b[key] for a,b in pairs];dd=[100*(b-a)/a for a,b in zip(aa,bb) if a]
    w.writerow([*key,statistics.median(aa),statistics.median(bb),statistics.median(dd) if dd else '',*[v for pair in zip(aa,bb) for v in pair]])
