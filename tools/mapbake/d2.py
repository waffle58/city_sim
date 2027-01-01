import csmap,validate as v,numpy as np,pickle,cv2,grid as g,preview
from scipy.spatial import cKDTree
m=csmap.read('cache/test.csmap');z=v.heights(m,'HGT0')-500;G=v.sampler(m,z)
T=pickle.load(open('cache/stage_terrain.pkl','rb'));R=pickle.load(open('cache/stage_hydro.pkl','rb'))
pts=np.vstack([r['pts'] for r in R]);t=cKDTree(pts[:,:2])
for x,zz in((546.9,-5718.6),(19980.8,7834.9),(15986.1,2428),(9200.6,1000.8),(-746.7,-6268.6),(2526,-5015.3),(440.8,-6478),(14139,5738)):
    d,k=t.query((x,zz));print(x,zz,np.round([float(g.sample(T['z8'],g.PLAY8,x,zz)),float(g.sample(T['z4'],g.PLAY4,x,zz)),float(G(x,zz)),d,*pts[k,2:4]],1))
S='C:/Users/waffle/AppData/Local/Temp/claude/s/990534524845/scratchpad/mapdata/'
L=np.load('cache/lidar_play.npy',mmap_mode='r')
def c(a,gr,x,zz,w):
    n=int(w/gr.spacing);i=int(gr.index(x-w/2));j=int(gr.index(zz-w/2));return cv2.resize(preview.hillshade(np.array(a[j:j+n,i:i+n]),gr.spacing),(600,600),interpolation=cv2.INTER_NEAREST)
rows=[]
for x,zz in((-800,-8270),(546.9,-5718.6)):
    rows.append(np.hstack([c(L,g.PLAY4,x,zz,500),c(T['z8'],g.PLAY8,x,zz,500),c(z,g.PLAY8,x,zz,500)]))
cv2.imwrite(S+'sp.png',np.vstack(rows))
