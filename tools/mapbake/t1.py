import time,pickle,terrain,cv2,numpy as np
t=time.time();r=terrain.bake();print(time.time()-t)
pickle.dump(r,open('cache/work_terrain.pkl','wb'),4)
