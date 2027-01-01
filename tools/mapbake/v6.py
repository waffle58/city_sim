import cv2,numpy as np,frame as f,grid as g,glob,os
S='C:/Users/waffle/AppData/Local/Temp/claude/s/990534524845/scratchpad/mapdata/'
def mosaic(kind,z):
    fs=glob.glob(f'cache/{kind}/{z}/*.jpg');xy=[tuple(map(int,os.path.basename(p)[:-4].split('_'))) for p in fs]
    x0=min(a for a,b in xy);y0=min(b for a,b in xy);x1=max(a for a,b in xy);y1=max(b for a,b in xy)
    o=np.zeros(((y1-y0+1)*256,(x1-x0+1)*256,3),np.uint8)
    for (x,y),p in zip(xy,fs):
        b=np.fromfile(p,np.uint8)
        if b.size<1500: continue
        i=cv2.imdecode(b,1)
        if i is not None:o[(y-y0)*256:(y-y0+1)*256,(x-x0)*256:(x-x0+1)*256]=i
    return o,x0*256,y0*256
c=cv2.imread(str(f.SRC/'colorsat.png'),-1)
G=g.COLR
cs=g.source_image(c[...,:3],G)
im={}
for k in('naip','sat'):
    m,ox,oy=mosaic(k,13);print(k,m.shape);im[k]=g.from_image(m,1/f.MPP,f.CX13-ox,f.CY13-oy,G)
def hp(a): a=a[...,1].astype(np.float32);return a-cv2.GaussianBlur(a,(0,0),12)
for r,cc in((1500,2200),(2500,2800),(700,1500),(3000,3300)):
    w=(slice(r,r+600),slice(cc,cc+600));hw=cv2.createHanningWindow((600,600),cv2.CV_32F)
    print(cv2.phaseCorrelate(hp(im['naip'][w]),hp(cs[w]),hw),cv2.phaseCorrelate(hp(im['sat'][w]),hp(cs[w]),hw))
w=(slice(1900,2350),slice(2500,2950))
cv2.imwrite(S+'cmp.png',np.hstack([cs[w],im['naip'][w],im['sat'][w]]))
m,_,_=mosaic('naip',13);cv2.imwrite(S+'naipall.png',cv2.resize(m,(1000,int(1000*m.shape[0]/m.shape[1])),interpolation=cv2.INTER_AREA))
