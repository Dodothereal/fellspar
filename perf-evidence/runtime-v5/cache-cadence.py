#!/usr/bin/env python3
"""Model only the sealed V4 mirror translation and age refresh predicates.
Actual renderer dirtiness/projection coverage can cause earlier refreshes.
"""
import csv,math,collections
from pathlib import Path
d=Path(__file__).parent
for n in ["A1","B1","B2","A2","odd"]:
    a=[list(map(float,r[1:])) for r in csv.reader((d/(n+".log")).open()) if r and r[0]=="native-water"]
    p=None
    captured=[]
    worst=0.
    age=0.
    # Open sea calm plane is -0.125 m. The original reflect capture
    # stores the mirrored eye; stale() compares the unreflected eye.
    for r in a:
        eye=r[17:20]
        tol=.26+abs(eye[1]+.125)*.036
        age+=r[1]*.001
        delta=math.dist(p,eye) if p else math.inf
        if p is None or delta>tol or age>=.32:
            p=eye
            captured.append(int(r[0]))
            age=0.
        else:
            worst=max(worst,delta)
    intervals=collections.Counter(b-a for a,b in zip(captured,captured[1:]))
    print(n,"translation_age_captures",len(captured),"intervals",dict(intervals),"max_modeled_reuse_shift_m",round(worst,4))
