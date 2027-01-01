import numpy as np,frame as f,grid as g,cv2,pickle
S='C:/Users/waffle/AppData/Local/Temp/claude/s/990534524845/scratchpad/mapdata/'
C=np.zeros((4096*3,4096*3),np.uint8);H=C.copy()
# canopy to mask grid
import glob
xs=[np.load(p) for p in glob.glob('cache/canopy/*.npz')]
x0=min(int(a['gx14']) for a in xs);y0=min(int(a['gy14']) for a in xs)
x1=max(int(a['gx14'])+a['cover'].shape[1] for a in xs);y1=max(int(a['gy14'])+a['cover'].shape[0] for a in xs)
c=np.zeros((y1-y0,x1-x0),np.uint8);h=c.copy()
for a in xs:
    r,cc=int(a['gy14'])-y0,int(a['gx14'])-x0;s=a['cover'].shape;c[r:r+s[0],cc:cc+s[1]]=a['cover'];h[r:r+s[0],cc:cc+s[1]]=a['height4']
k=2/f.MPP
cm=g.from_image(c,k,f.CX13*2-x0,f.CY13*2-y0,g.MASK);hm=g.from_image(h,k,f.CX13*2-x0,f.CY13*2-y0,g.MASK)
hh=hm/4.;m=cm>200;print(np.percentile(hh[m],[1,5,25,50,75,95,99,99.9]),m.mean())
cv2.imwrite(S+'chm.png',cv2.resize(np.dstack([cm,np.clip(hm*1.5,0,255).astype(np.uint8),cm*0]),(1300,1300),interpolation=cv2.INTER_AREA))
