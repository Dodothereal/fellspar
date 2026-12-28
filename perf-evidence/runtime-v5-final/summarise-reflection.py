#!/usr/bin/env python3
"""Read reported actual render decisions from the real V5 native replay."""
from pathlib import Path
import csv,sys,collections,statistics
root=Path(__file__).parent
for n in sys.argv[1:] or ["normal","odd"]:
    f=root/(n+".log")
    if not f.exists(): continue
    a=[list(map(float,r[1:])) for r in csv.reader(f.open()) if r and r[0]=='native-reflect']
    assert len(a)>0
    captured=[int(r[0]) for r in a if r[2]==1]
    result=dict(frames=len(a),asked=sum(r[1]==1 for r in a),actual_captures=len(captured),
        near_water=sum(r[3]==1 for r in a),visible_water=sum(r[4]==1 for r in a),water_taa_marker=sum(r[5]==1 for r in a),
        effective_world_reflections=sum(r[6]==2 for r in a),submerged_frames=sum(r[7]!=0 for r in a),
        max_capture_age_ms=round(max(r[8] for r in a)*1000,6),max_eye_displacement_m=round(max(r[9] for r in a),8),
        planes=sorted({r[10] for r in a}),capture_intervals=dict(collections.Counter(b-a for a,b in zip(captured,captured[1:]))))
    print(n,result)
    assert all(r[7]==0 and r[6]==2 and r[4]==1 and r[5]==1 for r in a)
    assert all(r[3]==1 for r in a)
    assert len(captured)>=len(a)-2
    assert max(r[9] for r in a)<=0.000101
