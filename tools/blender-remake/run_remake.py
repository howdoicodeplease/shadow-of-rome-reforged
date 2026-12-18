import sys, os, time
sys.path.insert(0, os.path.dirname(__file__))
import sorlib, numpy as np
args=sys.argv[sys.argv.index('--')+1:]
src, out = args[0], args[1]
t=time.time()
arm, parts = sorlib.load(src)
sorlib.set_skeleton(arm)
before=sum(sorlib.tri_count(o) for o in parts)
sorlib.remake(parts, os.path.dirname(src))
sorlib.limit_weights(parts)
after=sum(sorlib.tri_count(o) for o in parts)
sorlib.export(out, arm, parts)
print(f'REMAKE {src}: {before} -> {after} faces in {time.time()-t:.1f}s')
