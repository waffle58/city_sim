import time,pickle,hydro,cv2,numpy as np
r=pickle.load(open('cache/work_terrain.pkl','rb'))
t=time.time();v=hydro.bake(r);print(time.time()-t)
pickle.dump(v,open('cache/work_hydro.pkl','wb'),4)
L=sorted(v,key=lambda v:-len(v['pts']))
for x in L[:25]:
    p=x['pts'];print(x['name'],x['kind'],len(p),'w',p[0,3].round(1),p[-1,3].round(1),'y',p[0,2].round(1),p[-1,2].round(1),p[-1,:2].round())
