import csmap,validate as v,numpy as np,collections
m=csmap.read('cache/test.csmap');z=v.heights(m,'HGT0');G=v.sampler(m,z)
L=[]
for i,r in enumerate(m['ROAD']):
    if r['bridge']: continue
    p=r['pts'];g0=G(p[:,0],p[:,2]);d=p[:,1]-g0;ins=np.abs(p[:,[0,2]]).max(1)<20400
    for k in np.flatnonzero((np.abs(d)>1)&ins): L.append((i,r['cls'],k,len(p),p[k,0],p[k,2],p[k,1],d[k]))
print(len(L));L.sort(key=lambda a:-abs(a[-1]))
for a in L[:14]+L[40:200:12]: print(*[round(float(x),1) for x in a])
print(collections.Counter(a[1] for a in L), 'pos',sum(a[-1]>0 for a in L))
R=[]
for i,r in enumerate(m['RIVR']):
    p=r['pts'];ins=np.abs(p[:,:2]).max(1)<20400;d=p[:,2]-G(p[:,0],p[:,1])
    for k in np.flatnonzero((d<.05)&ins): R.append((i,k,len(p),p[k,0],p[k,1],p[k,2],d[k]))
    gp=np.hypot(*np.diff(p[:,:2],axis=0).T)
    for k in np.flatnonzero((gp<5)|(gp>25))[:2]: print('gap',i,k,len(p),gp[k])
print(len(R))
for a in R[::8]: print(*[round(float(x),2) for x in a])
