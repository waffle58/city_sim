import time,pickle,hydro,roads,carve,cv2,numpy as np,grid as g
r=pickle.load(open('cache/work_terrain.pkl','rb'))
t=time.time();v=hydro.bake(r);print(time.time()-t);pickle.dump(v,open('cache/work_hydro.pkl','wb'),4)
lk=hydro.lake_raster(r['lakes'],g.PLAY4);lv=np.array([0]+[l['surface'] for l in r['lakes']],np.float32)[lk]
ro=roads.bake(r,v,lk>0,lv);print(time.time()-t);pickle.dump(ro,open('cache/work_roads.pkl','wb'),4)
z=r['z8'].copy();carve.roads(z,g.PLAY8,ro);carve.rivers(z,g.PLAY8,v);print(time.time()-t);np.save('cache/work_z8.npy',z)
