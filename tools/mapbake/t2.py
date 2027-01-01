import pickle,cv2,numpy as np,grid as g,sys
S='C:/Users/waffle/AppData/Local/Temp/claude/s/990534524845/scratchpad/mapdata/'
r=pickle.load(open('cache/work_terrain.pkl','rb'))
def sh(a,c,sun=(-.5,-.5)):
    gz,gx=np.gradient(a,c);n=1/np.sqrt(1+gx*gx+gz*gz);v=np.clip((gx*.55+gz*.55+.65)*n*230,0,255)
    o=np.dstack([v]*3);w=a<0;d=np.clip(-a/40,0,1)[...,None]**.5
    o=np.where(w[...,None],o*.35+np.array([190,140,70])*(1-d)+np.array([90,30,10])*d,o);return o.clip(0,255).astype(np.uint8)
def crop(x,z,n,name,key='z8',gr=g.PLAY8):
    i,j=int(gr.index(x)),int(gr.index(z));cv2.imwrite(S+name,sh(r[key][max(j,0):j+n,max(i,0):i+n],gr.spacing))
cv2.imwrite(S+'a_full.png',cv2.resize(sh(r['z8'],8),(1280,1280),interpolation=cv2.INTER_AREA))
crop(-8500,-18000,900,'a_coast.png');crop(13500,5000,875,'a_seam.png');crop(-2000,-17500,700,'a_neah.png');crop(3000,6500,900,'a_seamw.png');crop(-7500,2500,900,'a_ozette.png')
cv2.imwrite(S+'a_world.png',cv2.resize(sh(r['z16'],16),(1280,1280),interpolation=cv2.INTER_AREA))
