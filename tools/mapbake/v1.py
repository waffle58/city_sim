import numpy as np,cv2,frame as f
S='C:/Users/waffle/AppData/Local/Temp/claude/s/990534524845/scratchpad/mapdata/'
d=np.load('cache/lidar_play.npy',mmap_mode='r')
def hs(a,c):
    gy,gx=np.gradient(a,c);n=1/np.sqrt(1+gx*gx+gy*gy);return np.clip((gx*.5+gy*.5+.7)*n*200,0,255)
a=d[::8,::8];o=np.dstack([hs(np.array(a),32)]*3)
for lo,hi,c in((-9,-.01,(255,0,0)),(-.01,.01,(0,0,255)),(.01,.6,(255,160,0)),(.6,1.2,(255,255,0)),(1.2,2,(0,255,255))): 
    m=(a>=lo)&(a<hi);o[m]=c
cv2.imwrite(S+'play.png',o.astype(np.uint8))
import glob
r,c=3900,0
def crop(x,z,name,n=900):
    i=int((x+20600)/4);j=int((z+20600)/4);a=np.array(d[j:j+n,i:i+n]);o=np.dstack([hs(a,4)]*3)
    for lo,hi,co in((-9,-.01,(255,0,0)),(-.01,.01,(0,0,255)),(.01,.6,(255,160,0)),(.6,1.2,(255,255,0)),(1.2,2,(0,255,255))):
        m=(a>=lo)&(a<hi);o[m]=o[m]*.3+np.array(co)*.7
    cv2.imwrite(S+name,o.astype(np.uint8))
crop(-3800,-12600,'k1.png');crop(-8200,3200,'k2.png');crop(16000,5000,'k3.png')
