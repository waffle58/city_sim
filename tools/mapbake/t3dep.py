import fetch,frame as f,sys,numpy as np,cv2,tifffile,io,time
S='C:/Users/waffle/AppData/Local/Temp/claude/s/990534524845/scratchpad/mapdata/'
res=156543.03392804097/2**14; half=20037508.342789244
def hs(a,c=6.36):
    gy,gx=np.gradient(a,c);n=1/np.sqrt(1+gx*gx+gy*gy);return np.clip((gx*.5+gy*.5+.7)*n*200,0,255)
for px,py,name in((1400,580,'u1.png'),(3100,1350,'u2.png'),(1700,2600,'u3.png'),(2900,2200,'u4.png')):
    gx,gy=(px-1950+f.CX13+2.38)*2,(py-1950+f.CY13+2.2)*2
    x0=gx*res-half;y1=half-gy*res;w=900
    u=f"https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer/exportImage?bbox={x0},{y1-w*res},{x0+w*res},{y1}&bboxSR=3857&imageSR=3857&size={w},{w}&format=tiff&pixelType=F32&interpolation=RSP_BilinearInterpolation&f=image"
    t=time.time();b=fetch.get(u);a=tifffile.imread(io.BytesIO(b));print(name,len(b),time.time()-t,a.dtype,a.shape,a.min(),a.max())
    a=np.where(a<-1000,0,a);v=hs(a);o=np.dstack([v]*3);o[a<=0]=o[a<=0]*.5+[90,30,0]
    cv2.imwrite(S+name,o.astype(np.uint8))
