import numpy as np,cv2,grid as g,terrain
S='C:/Users/waffle/AppData/Local/Temp/claude/s/990534524845/scratchpad/mapdata/'
d=np.load('cache/lidar_play.npy')
t=(np.abs(d-cv2.blur(d,(3,3)))<0.006).astype(np.float32)
P=g.PLAY4.index(terrain.OLD_SURVEY[:11]);P=np.vstack([P[:10],[10296,9800.]])
L=g.PLAY4.index(terrain.OLD_SURVEY[[14,15,16]]);P=np.vstack([[6560,10296.],L,P])  # open path, west side up, then clockwise
Q=[P[0]]
for a,b in zip(P[:-1],P[1:]): 
    n=max(1,int(np.hypot(*(b-a))//500))
    for k in range(1,n+1): Q.append(a+(b-a)*k/n)
P=np.array(Q)
def sc(a,b):
    l=np.hypot(*(b-a)); 
    if l<30: return -1
    u=(b-a)/l;n=np.array([-u[1],u[0]]);s=np.arange(4,l-4,1.5);v=0
    for o in range(1,14):
        for sg in(1,-1):
            q=a+u*s[:,None]+n*sg*(o+.5);x=np.clip(q[:,0].astype(int),0,10300);y=np.clip(q[:,1].astype(int),0,10300)
            v+=sg*t[y,x].mean()
    return v/13
def tot(P,i): return sum(sc(P[j],P[j+1])*np.hypot(*(P[j+1]-P[j])) for j in range(max(i-1,0),min(i+1,len(P)-1)))
for step in(24,12,6,3,1.5,.75):
    for it in range(12):
        ch=0
        for i in range(len(P)):
            best=tot(P,i);b0=P[i].copy()
            for dx in(-1,0,1):
                for dy in(-1,0,1):
                    q=P.copy();q[i]=b0+np.array([dx,dy])*step
                    v=tot(q,i)
                    if v>best+.05: best=v;P[i]=q[i];ch=1
        if not ch:break
    print(step,np.mean([sc(P[j],P[j+1]) for j in range(len(P)-1)]))
print([round(sc(P[j],P[j+1]),2) for j in range(len(P)-1)])
W=P*4-20600
print(np.round(W).astype(int).tolist())
a=d
def hs(a,c=4):
    gy,gx=np.gradient(a,c);n=1/np.sqrt(1+gx*gx+gy*gy);return np.clip((gx*.5+gy*.5+.7)*n*200,0,255)
im=[]
for i in(4,7,11,14):
    x,y=np.round(P[i]).astype(int);x0=min(max(x-225,0),10301-450);y0=min(max(y-225,0),10301-450)
    o=np.dstack([hs(a[y0:y0+450,x0:x0+450])]*3).astype(np.uint8).copy();cv2.polylines(o,[np.round(P-[x0,y0]).astype(np.int32)],False,(0,0,255),1);im.append(o)
cv2.imwrite(S+'s.png',np.vstack([np.hstack(im[:2]),np.hstack(im[2:])]))
