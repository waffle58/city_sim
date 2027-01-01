import numpy as np,cv2
from scipy import ndimage as nd
S='C:/Users/waffle/AppData/Local/Temp/claude/s/990534524845/scratchpad/mapdata/'
d=np.load('cache/lidar_play.npy')
flat=(np.abs(nd.maximum_filter(d,3)-nd.minimum_filter(d,3))<0.02)
print(flat.mean())
l,n=nd.label(flat);c=np.bincount(l.ravel());ids=np.argsort(-c[1:])[:45]+1
sl=nd.find_objects(l)
for i in ids:
    s=sl[i-1];print(i,c[i]*16/1e6,round(float(np.median(d[s][l[s]==i])),2),'x',s[1].start*4-20600,s[1].stop*4-20600,'z',s[0].start*4-20600,s[0].stop*4-20600)
cv2.imwrite(S+'flat.png',cv2.resize((flat*255).astype(np.uint8),(1290,1290),interpolation=cv2.INTER_AREA))
print(d[int((20600-15500)/4),int((20600+1200)/4)-50:int((20600+1200)/4)+50:5])
