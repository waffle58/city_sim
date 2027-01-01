import sys,cv2,numpy as np,frame as f
exec(open('check_reg.py').read().split("m,ox,oy=")[0])
S='C:/Users/waffle/AppData/Local/Temp/claude/s/990534524845/scratchpad/mapdata/'
m,ox,oy=mosaic('dem',14,'png',41600);d=dec(m);np.save(S+'d14.npy',d);print(d.shape,d.min())
def hs(a,c=6.36):
    gy,gx=np.gradient(a,c);n=1/np.sqrt(1+gx*gx+gy*gy);return np.clip((gx*.5+gy*.5+.7)*n*200,0,255)
def crop(px,py,w,name):
    gx,gy=(px-1950+f.CX13+2.38)*2-ox,(py-1950+f.CY13+2.2)*2-oy
    a=d[int(gy):int(gy)+w,int(gx):int(gx)+w];v=hs(a);o=np.dstack([v]*3);o[a<=0]=o[a<=0]*.5+[90,30,0];o[a<-60]=(0,0,255)
    cv2.imwrite(S+name,o)
crop(1400,580,900,'l1.png');crop(3100,1350,900,'l2.png');crop(1700,2600,900,'l3.png')
