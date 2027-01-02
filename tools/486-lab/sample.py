from pathlib import Path
import sys,re,subprocess as sp,os,hashlib,csv,random
p=Path(__file__).parent
tags=sys.argv[2:]
reps=int(sys.argv[1])
cases=[('text','basic'),('text','kitchen-sink'),('text','httpforever'),('text','lists'),('text','forms'),('text','stress'),('view','basic'),('view','kitchen-sink'),('view','httpforever'),('view','images'),('full','kitchen-sink'),('full','httpforever'),('full','images'),('full','about:attestations')]
env={**os.environ,'M33_MEMINFO':str(p/'small-memory.txt')}
def cmd(tag,kind,case,dest):
 data=case if ':' in case else str(p/'stress.html') if case=='stress' else 'fixtures/'+case+'.html'
 if kind=='text': return [p/'price'/tag,'--headless','--dump-text',data]
 return [p/'price'/tag,'--headless','--dump-png',data,dest]+(['--viewport-height','480'] if kind=='view' else [])
def eq():
 for kind,case in cases:
  for tag in tags:
   path=p/'proof'/f'{tag}.{kind}.{case}'
   opts=cmd(tag,kind,case,path)
   with path.open('wb') if kind=='text' else open('/dev/null','wb') as f:
    sp.run(opts,stdout=f,env=env,check=True)
   ref=p/'proof'/f'base.{kind}.{case}'
   if ref.read_bytes()!=path.read_bytes():print('DIFF',tag,kind,case,flush=True)
  print('checked',kind,case,flush=True)
if reps==0:eq();sys.exit()
g=random.Random(161)
out=p/'profiles'/('vs-'+'-'.join(tags)+'.csv')
with out.open('w') as out:
 w=csv.writer(out)
 w.writerow(['sample','name','mode','fixture','wall_us','user_us','system_us','rss_kib','minflt'])
 for k in range(-1,reps):
  order=list(cases);g.shuffle(order)
  for kind,case in order:
   items=list(tags);g.shuffle(items)
   args=[]
   for tag in items:args+=cmd(tag,kind,case,'/dev/null')+['--next']
   lines=sp.check_output(['taskset','-c',str(max(os.sched_getaffinity(0))),p/'run',*args],env=env,text=True).splitlines()
   assert len(lines)==len(items)
   for tag,line in zip(items,lines):
    if k>=0: w.writerow([k,tag,kind,case,*line.split()])
   out.flush()
  print('round',k,flush=True)
