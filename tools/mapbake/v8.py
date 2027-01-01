import csmap,cv2,numpy as np
S='C:/Users/waffle/AppData/Local/Temp/claude/s/990534524845/scratchpad/mapdata/'
m=csmap.read('cache/test.csmap');k=m['MASK']['data'];sp=m['MASK']['spacing'];o=m['MASK']['ox']
def c(x,z,n=450):
    i=int((x-o)/sp)-n//2;j=int((z-o)/sp)-n//2;return k[j:j+n,i:i+n]
t=[]
for x,z in((-6300,5500),(5500,1500)):
    a=c(x,z);t.append(np.hstack([cv2.resize(i,(600,600),interpolation=cv2.INTER_NEAREST) for i in(a[...,0],a[...,1],np.maximum(a[...,2],0),a[...,3])]))
cv2.imwrite(S+'mk.png',np.vstack(t)); c0=m['COLR'];a=c0['data']
i=int((-6300-c0['ox'])/c0['spacing']);j=int((3000-c0['oz'])/c0['spacing'])
i2=int((5500-c0['ox'])/c0['spacing']);j2=int((1000-c0['oz'])/c0['spacing'])
cv2.imwrite(S+'co.png',np.hstack([a[j-350:j+350,i-350:i+350],a[j2-350:j2+350,i2-350:i2+350]])[...,::-1])
