import fetch,frame as f,numpy as np,cv2,tifffile,io,json
S='C:/Users/waffle/AppData/Local/Temp/claude/s/990534524845/scratchpad/mapdata/'
half=20037508.342789244; k=156543.03392804097/8192/f.MPP
def bbox(x0,z0,x1,z1):
    g=lambda x,z:(f.world_to_global_px(x,z,13))
    r=156543.03392804097/8192;a=g(x0,z0);b=g(x1,z1)
    return f"{a[0]*r-half},{half-b[1]*r},{b[0]*r-half},{half-a[1]*r}"
B=bbox(-40000,-40000,40000,40000)
for n,u in(("noaa","https://gis.ngdc.noaa.gov/arcgis/rest/services/DEM_mosaics/DEM_all/ImageServer"),("3dep","https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer")):
  try:
    b=fetch.get(f"{u}/exportImage?bbox={B}&bboxSR=3857&imageSR=3857&size=1200,1200&format=tiff&pixelType=F32&interpolation=RSP_BilinearInterpolation&f=image",tries=2)
    a=tifffile.imread(io.BytesIO(b)).astype(np.float32);print(n,a.shape,a.min(),a.max(),np.percentile(a,[1,10,30,50]))
    a=np.where(a<-5000,-999,a);np.save(S+n+'.npy',a)
    gy,gx=np.gradient(a,66);v=np.clip(128+(gx+gy)*300,0,255);o=np.dstack([v]*3);o[a<0]=np.clip(np.stack([255+a[a<0]*.6,150+a[a<0],60+a[a<0]],-1),0,255);o[a==0]=(0,0,255);o[a<=-999]=(255,0,255);cv2.imwrite(S+n+'.png',o.astype(np.uint8))
  except Exception as e: print(n,e)
for z,y,x in((13,2839,1260),(13,2825,1275),(14,5690,2525)):
  b=fetch.get(f"https://basemap.nationalmap.gov/arcgis/rest/services/USGSImageryOnly/MapServer/tile/{z}/{y}/{x}",tries=2);print(z,len(b),b[:4]);open(S+f'naip{z}_{x}.jpg','wb').write(b)
