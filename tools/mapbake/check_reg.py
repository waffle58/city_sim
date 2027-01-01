import cv2,numpy as np,frame as f
def mosaic(kind,z,ext,extent):
    x0,y0=[int(v//256) for v in f.world_to_global_px(-extent/2,-extent/2,z)]
    x1,y1=[int(v//256) for v in f.world_to_global_px(extent/2,extent/2,z)]
    o=np.zeros(((y1-y0+1)*256,(x1-x0+1)*256,3),np.uint8)
    for y in range(y0,y1+1):
        for x in range(x0,x1+1):
            o[(y-y0)*256:(y-y0+1)*256,(x-x0)*256:(x-x0+1)*256]=cv2.imread(str(f.CACHE/kind/str(z)/f'{x}_{y}.{ext}'))
    return o,x0*256,y0*256
def dec(o):
    o=o.astype(np.float32); return o[...,2]*256+o[...,1]+o[...,0]/256-32768
m,ox,oy=mosaic('dem',13,'png',81500); d=dec(m)
print(d.shape,d.min(),d.max())
h=cv2.imread(str(f.SRC/(f.STEM+'16bit.png')),0).astype(np.float32)*2.19086-49.23
gx0,gy0=f.CX13-1950-ox,f.CY13-1950-oy; print('offset',gx0,gy0)
M=np.float32([[1,0,gx0],[0,1,gy0]])
e=cv2.warpAffine(d,M,(3900,3900),flags=cv2.INTER_LINEAR|cv2.WARP_INVERSE_MAP)
for (y,x) in((2200,2200),(900,1900),(3000,3000),(1700,2700),(1500,2100),(700,1550)):
    a=h[y:y+512,x:x+512];b=e[y:y+512,x:x+512]
    a=a-cv2.GaussianBlur(a,(0,0),15);b=b-cv2.GaussianBlur(b,(0,0),15)
    print(y,x,cv2.phaseCorrelate(a,b,cv2.createHanningWindow((512,512),cv2.CV_32F)))
land=(h>12)&(e>12)
r=(h-e)[land];print('res',np.percentile(r,[1,5,25,50,75,95,99]))
A=np.polyfit(h[land],e[land],1);print(A)
r=(h-e); v=np.clip(r*2+128,0,255).astype(np.uint8)
S='C:/Users/waffle/AppData/Local/Temp/claude/s/990534524845/scratchpad/mapdata/'
cv2.imwrite(S+'diff.png',cv2.resize(v,(1300,1300),interpolation=cv2.INTER_AREA))
cv2.imwrite(S+'dem.png',np.clip(cv2.resize(d,(1300,1300),interpolation=cv2.INTER_AREA)*.3+60,0,255).astype(np.uint8))
s,_,_=mosaic('sat',13,'jpg',80500);print(s.shape);cv2.imwrite(S+'sat.png',cv2.resize(s,(1300,1300),interpolation=cv2.INTER_AREA))
M=np.float32([[1,0,gx0+2.38],[0,1,gy0+2.2]])
e=cv2.warpAffine(d,M,(3900,3900),flags=cv2.INTER_LINEAR|cv2.WARP_INVERSE_MAP)
for (y,x) in((2200,2200),(900,1900),(3000,3000)):
    a=h[y:y+512,x:x+512];b=e[y:y+512,x:x+512]
    a=a-cv2.GaussianBlur(a,(0,0),15);b=b-cv2.GaussianBlur(b,(0,0),15)
    print(y,x,cv2.phaseCorrelate(a,b,cv2.createHanningWindow((512,512),cv2.CV_32F)))
sh=np.round((h+49.23)/2.19086).astype(int)
for s in range(0,256,15):
    m=sh==s
    print(s,round(s*2.19086-49.23,1),m.sum(),np.percentile(e[m],[2,25,50,75,98]).round(1))
import csv
n=0
for r in csv.DictReader(open(f.SRC/(f.STEM+'splines.csv'))):
    if r['layer']=='roads':
        n+=1
        if n%2500==0:
            x,y=float(r['pixel_x']),float(r['pixel_y']); print(r['z_m'],h[int(y),int(x)],e[int(y),int(x)])
