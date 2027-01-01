import numpy as np,cv2,grid as g,terrain
S='C:/Users/waffle/AppData/Local/Temp/claude/s/990534524845/scratchpad/mapdata/'
d=np.load('cache/lidar_play.npy')
import numpy as np
r0,c0=6200,6000
a=d[r0:,c0:];rough=np.abs(a-cv2.blur(a,(3,3)))
t=(rough<0.006).astype(np.float32);t=cv2.blur(t,(5,5))
o=np.dstack([cv2.resize(t*255,None,fx=.25,fy=.25,interpolation=cv2.INTER_AREA)]*3).astype(np.uint8).copy()
p=np.round((g.PLAY4.index(terrain.OLD_SURVEY)-[c0,r0])/4).astype(np.int32);cv2.polylines(o,[p],True,(0,0,255),1)
print(o.shape);cv2.imwrite(S+'t.png',o)
