import sys; sys.path.insert(0,'tools/mapbake')
import csmap, numpy as np, heapq, math
from scipy.ndimage import map_coordinates, gaussian_filter
m=csmap.read('mapssources/presets/cape_flattery.csmap'); R=m['ROAD']
h=m['HGT0']; print({k:(v if np.isscalar(v) else v.shape) for k,v in h.items()})
H=h['off']+h['raw'].astype(np.float32)*h['scale']
def hz(x,z,H=H): return map_coordinates(H,[(np.asarray(z)-h['oz'])/h['spacing'],(np.asarray(x)-h['ox'])/h['spacing']],order=1,mode='nearest')
S=20.; X0,Z0,X1,Z1=16500,-6000,19940,0
xs=np.arange(X0,X1+1,S); zs=np.arange(Z0,Z1+1,S); gx,gz=np.meshgrid(xs,zs); G=hz(gx,gz)
q0=np.asarray(m['RIVR'][0]['pts']);print(q0[:2]);RZ=2
riv=np.zeros(G.shape,bool)
for r in m['RIVR']:
    p=r.get('pts'); 
    p=np.asarray(p)
    for a in p:
        i=int(round((a[RZ]-Z0)/S)); j=int(round((a[0]-X0)/S))
        if 0<=i<G.shape[0] and 0<=j<G.shape[1]: riv[i,j]=1
print('river cells',riv.sum(), m['RIVR'][0].keys())
def line(pred):
    return np.concatenate([np.asarray(r['pts']) for r in R if pred(r)])
A=line(lambda r:r['name']=='State Highway 112' and r['cls']==1); B=line(lambda r:r['name']=='Hoko Ozette Road' and r['cls']==2)
def mark(L,lo):
    d={}
    for a in L:
        if a[0]<lo or a[0]>19850: continue
        i=int(round((a[2]-Z0)/S)); j=int(round((a[0]-X0)/S))
        if 0<=i<G.shape[0] and 0<=j<G.shape[1]: d[(i,j)]=a
    return d
SA,SB=mark(A,17700),mark(B,16600)
D=[(1,0),(2,1),(1,1),(1,2),(0,1),(-1,2),(-1,1),(-2,1),(-1,0),(-2,-1),(-1,-1),(-1,-2),(0,-1),(1,-2),(1,-1),(2,-1)]
nd=16; dist={}; prev={}; q=[]
for (i,j) in SA:
    for d in range(nd): s=(i,j,d); dist[s]=0; heapq.heappush(q,(0,s))
end=None
slopez,slopex=np.gradient(G,S)
while q:
    c,s=heapq.heappop(q)
    if c>dist[s]: continue
    i,j,d=s
    if (i,j) in SB: end=s;break
    for dd in (-1,0,1):
        e=(d+dd)%nd; di,dj=D[e]; 
        # steps 2x for turn radius
        a,b=i+2*di,j+2*dj
        if not(0<=a<G.shape[0] and 0<=b<G.shape[1]): continue
        L=2*S*math.hypot(di,dj); g=abs(G[a,b]-G[i,j])/L
        cross=abs(slopez[i,j]*dj-slopex[i,j]*di)/math.hypot(di,dj)
        k=1+ (g/0.05)**2*.5 + (200*(g-.08) if g>.08 else 0)+cross*4+abs(dd)*.6+ (15 if riv[min(i,a):max(i,a)+1,min(j,b):max(j,b)+1].any() else 0)+(50 if G[a,b]<503.5 else 0)
        n=(a,b,e); nc=c+L*k
        if nc<dist.get(n,1e18): dist[n]=nc; prev[n]=s; heapq.heappush(q,(nc,n))
print(end,dist.get(end))
P=[end]
while P[-1] in prev: P.append(prev[P[-1]])
P=P[::-1]
pts=np.array([[xs[j],zs[i]] for i,j,_ in P]); pts[0]=SA[P[0][:2]][[0,2]]; pts[-1]=SB[P[-1][:2]][[0,2]]
# chaikin-ish smooth: resample 12 m and gaussian with fixed ends
def resample(p,st):
    d=np.r_[0,np.cumsum(np.linalg.norm(np.diff(p,axis=0),axis=1))]; n=int(round(d[-1]/st)); t=np.linspace(0,d[-1],n+1)
    return np.c_[[np.interp(t,d,p[:,k]) for k in range(p.shape[1])]].T
p=resample(pts,12)
def sm(v,s): # odd reflection keeps ends
    n=int(4*s); w=np.r_[2*v[0]-v[n:0:-1],v,2*v[-1]-v[-2:-n-2:-1]]; return gaussian_filter(w,s)[n:-n]
p=np.c_[sm(p[:,0],4),sm(p[:,1],4)]; p=resample(p,12)
g=hz(p[:,0],p[:,1]); ya=SA[P[0][:2]][1]; yb=SB[P[-1][:2]][1]
y=g.copy(); y[0]=ya;y[-1]=yb; y=sm(y,7)
y[0]=ya; y[-1]=yb
# limit grade by relaxation
for _ in range(3000):
    dy=np.diff(y); lim=.08*12; ex=np.clip(np.abs(dy)-lim,0,None)*np.sign(dy)*.5
    y[:-1]+=ex; y[1:]-=ex; y[0]=ya;y[-1]=yb
print('len',12*(len(p)-1),'grade max',np.abs(np.diff(y)).max()/12,'cut',(g-y).max(),'fill',(y-g).max(),'mean',np.abs(y-g).mean(), 'top',y.max())
# radius
t=np.diff(p,axis=0);a=np.unwrap(np.arctan2(t[:,1],t[:,0])); print('min R',12/np.abs(np.diff(a)).max())
for q_,y_ in list(zip(p,y))[::12]: print(q_.round(),y_.round(1))
np.save('/c/Users/waffle/AppData/Local/Temp/claude/s/382745075773/scratchpad/link.npy'.replace('/c/','C:/'),np.c_[p[:,0],y,p[:,1]])
# Ozette radii
for nm,L in (('Hoko',lambda r:r['name']=='Hoko Ozette Road' and r['cls']==2),('SR',lambda r:r['name']=='State Highway 112')):
    w=[]
    for r in R:
        if L(r) and r['pts'][:,0].max()<20100:
            q_=r['pts'][:,[0,2]]
            if len(q_)<4: continue
            t=np.diff(q_,axis=0);a=np.unwrap(np.arctan2(t[:,1],t[:,0])); l=np.linalg.norm(t,axis=1)[1:]; k=np.abs(np.diff(a))/l
            w+= [(1/max(v,1e-4),*pp) for v,pp in zip(k,q_[1:-1])]
    w.sort(); print(nm,[tuple(round(float(v)) for v in e) for e in w[:10]])
print('---fills')
d=y-g
for i in range(len(p)):
    if abs(d[i])>4: print(i,p[i].round(),round(float(y[i]),1),round(float(d[i]),1),end='; ')
