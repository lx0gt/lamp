import numpy as np, sys, os, glob, json, time
from madmom.features.downbeats import RNNDownBeatProcessor, DBNDownBeatTrackingProcessor
from madmom.audio.signal import Signal
r=RNNDownBeatProcessor(); d=DBNDownBeatTrackingProcessor(beats_per_bar=[3,4],fps=100,min_bpm=60,max_bpm=200)
k,n=int(sys.argv[1]),int(sys.argv[2]); os.makedirs('out',exist_ok=True)
fs=sorted(glob.glob('/tmp/kind/a/0_*.f32'))+sorted(glob.glob('/tmp/kind/a/1_*.f32'))[::4]
import random; random.Random(3).shuffle(fs)
for f in fs[k::n]:
    o='out/'+os.path.basename(f)[:-4]+'.txt'
    if os.path.exists(o): continue
    t=time.time(); x=np.fromfile(f,np.float32).reshape(-1,2).mean(1); x=(np.clip(x,-1,1)*32767).astype(np.int16); a=r(Signal(x,sample_rate=44100,num_channels=1)); b=d(a); np.savetxt(o,b,fmt='%.3f'); print(o,len(b),round(time.time()-t,1),flush=True)
