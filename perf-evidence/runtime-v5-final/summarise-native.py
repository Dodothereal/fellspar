#!/usr/bin/env python3
"""Summarize actual native water-walk render/pacing telemetry."""
from pathlib import Path
import csv,statistics as st,math,sys
D=Path(__file__).parent
rows={}
def pct(x,p):
    x=sorted(x)
    return x[min(len(x)-1, int(len(x)*p))]
for name in sys.argv[1:] or ('A1','B1','B2','A2','odd'):
    f=D/(name+'.log')
    if not f.exists(): continue
    a=[list(map(float,r[1:])) for r in csv.reader(f.open()) if r and r[0]=='native-water']
    if not a:
        print(name,'NO FRAMES')
        continue
    dts=[r[1] for r in a]
    # Every acquired native frame's physical window, surface configuration,
    # actual drawable extent and actual 3D target must all agree at 100%.
    bad=sum(not (r[5:7]==r[7:9]==r[9:11]==r[11:13] and r[13]==1.) for r in a)
    velocities=[(a[i][17]-a[i-1][17])*1000/a[i][1] for i in range(30,len(a)) if a[i][1]>0]
    speederr=[abs(v-4.4) for v in velocities]
    xyz={tuple(map(int,r[5:7])) for r in a}
    row={
        'frames':len(a), 'fps':round(1000/st.mean(dts),3),
        'dt50_ms':round(pct(dts,.50),3),'dt95_ms':round(pct(dts,.95),3),'dt99_ms':round(pct(dts,.99),3),
        'dtmax_ms':round(max(dts),3),'long_intervals':sum(x>25 for x in dts),
        'acquire50_ms':round(pct([r[2] for r in a],.5),3),'acquire99_ms':round(pct([r[2] for r in a],.99),3),
        'prepare50_ms':round(pct([r[4] for r in a],.5),3),'prepare99_ms':round(pct([r[4] for r in a],.99),3),
        'submit50_ms':round(pct([r[3] for r in a],.5),3),'submit99_ms':round(pct([r[3] for r in a],.99),3),
        'mismatched_frames':bad, 'sizes':str(xyz),
        'eye_y_min':round(min(r[18] for r in a),5),'eye_y_max':round(max(r[18] for r in a),5),
        'eye_x_speed50_mps':round(st.median(velocities),5) if velocities else None,
        'eye_x_speed_error99_mps':round(pct(speederr,.99),5) if speederr else None,
        'walk_distance':round(a[-1][14]-a[0][14],4),
    }
    rows[name]=row
    print(name,row)
