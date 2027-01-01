import csmap,validate as v,numpy as np,cv2
m=csmap.read('cache/test.csmap');z=v.heights(m,'HGT0')
for ax in(0,1):
    r=np.abs(np.diff(z,2,axis=ax)).mean(1-ax);q=r/cv2.medianBlur(r.astype(np.float32).reshape(-1,1),5).ravel().clip(.02)
    for i in np.argsort(-q)[:6]:
        d=np.abs(np.diff(z,2,axis=ax)); line=d[i] if ax==0 else d[:,i]; base=np.median(np.stack([d[i+k] if ax==0 else d[:,i+k] for k in(-3,-2,2,3)]),0)
        e=line-base; j=np.argsort(-e)[:400]; print(ax,i,q[i].round(2),'pos',(i+1)*8-20512,'span',np.percentile(j*8-20512,[5,50,95]),e[j].mean())
for l in m['LAKE']:
    ring=l['rings'][0]
    if np.abs(ring).max()>20400: continue
    a=ring.min(0);b=ring.max(0);gx,gz=np.meshgrid(np.linspace(a[0],b[0],60),np.linspace(a[1],b[1],60));P=np.column_stack([gx.ravel(),gz.ravel()]).astype(np.float32)
    d=np.array([cv2.pointPolygonTest(ring.reshape(-1,1,2).astype(np.float32),(float(x),float(y)),True) for x,y in P])
    for s in l['rings'][1:]: d=np.minimum(d,-np.array([cv2.pointPolygonTest(s.reshape(-1,1,2).astype(np.float32),(float(x),float(y)),True) for x,y in P]))
    g=v.sampler(m,z)(P[:,0],P[:,1]);bad=(d>14)&(g>=l['surface']-.05)
    if bad.sum(): print(l['name'],l['surface'],len(ring),bad.sum(),P[bad][:3],g[bad][:3],d[bad][:3])
