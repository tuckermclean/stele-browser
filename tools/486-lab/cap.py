from pathlib import Path
import os,sys,resource,subprocess as sp
p=Path(__file__).parent
probes=[('terms',['--dump-text','fixtures/kitchen-sink.html']),('news',['--dump-png','fixtures/httpforever.html','/dev/null']),('kitchen',['--dump-png','fixtures/kitchen-sink.html','/dev/null']),('about',['--dump-png','about:attestations','/dev/null'])]
for doc,args in probes:
 for tag in sys.argv[1:]:
  bits=''
  for size in [10,12,14,16,20,24]:
   def constrain():
    resource.setrlimit(resource.RLIMIT_CORE, (0,0))
    resource.setrlimit(resource.RLIMIT_AS, (size*1048576,)*2)
   r=sp.run([p/'price'/tag,'--headless',*args],stdout=sp.DEVNULL,stderr=sp.PIPE,preexec_fn=constrain,env={**os.environ,'M33_MEMINFO':str(p/'small-memory.txt')})
   bits+='.' if r.returncode==0 else 'x'
  print(doc,tag,bits,flush=True)
