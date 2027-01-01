import numpy as np,cv2
S='C:/Users/waffle/AppData/Local/Temp/claude/s/990534524845/scratchpad/mapdata/'
d=np.load('cache/lidar_play.npy')
r=np.abs(d-cv2.blur(d,(3,3)));sl=np.abs(cv2.Sobel(d,cv2.CV_32F,1,0))+np.abs(cv2.Sobel(d,cv2.CV_32F,0,1))
q=cv2.resize(cv2.blur(r,(9,9)),(1288,1288),interpolation=cv2.INTER_AREA);q2=cv2.resize(cv2.blur(sl,(9,9)),(1288,1288),interpolation=cv2.INTER_AREA)
v=np.clip(q/(q2+.3)*2500,0,255);cv2.imwrite(S+'rough.png',v.astype(np.uint8))
w=np.load('cache/lidar_world.npy');gy,gx=np.gradient(w,16);n=1/np.sqrt(1+gx*gx+gy*gy)
v=np.clip((gx*.5+gy*.5+.7)*n*200,0,255);v[w==0]=60
cv2.imwrite(S+'w.png',cv2.resize(v,(1280,1280),interpolation=cv2.INTER_AREA).astype(np.uint8))
cv2.imwrite(S+'w1.png',v[3700:4600,3900:4800].astype(np.uint8));cv2.imwrite(S+'w2.png',v[200:1100,4000:4900].astype(np.uint8))
