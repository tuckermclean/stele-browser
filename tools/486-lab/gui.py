from pathlib import Path
import subprocess as sp,sys,os,re,time,hashlib,select,random,csv
d=Path(__file__).parent
binary=sys.argv[2:]
repeats=int(sys.argv[1])
def x(*a):
 return sp.check_output(['xdotool',*map(str,a)],text=True,timeout=4).strip()
def snap(key):
 b=sp.check_output(['xwd','-silent','-id',win],timeout=4)
 return hashlib.sha256(b[-w*h*4:]).hexdigest()[:20]
def wait(test):
 end=time.monotonic()+10
 while app.poll() is None and time.monotonic()<end:
  if select.select([app.stderr],[],[],.2)[0]:
   l=app.stderr.readline()
   a=re.search(rb'preview_us=(\d+) .*_us=(\d+) images_done=true scroll_x=\d+ scroll_y=(\d+)',l)
   if a and test(int(a[3])):return int(a[1]),int(a[2]),int(a[3])
 raise ValueError((tag,app.poll()))
def mem():
 s=Path('/proc/'+str(app.pid)+'/status').read_text()
 return [int(re.search(k+r':\s+(\d+)',s)[1]) for k in ['VmHWM','VmRSS','RssAnon']]
out=open(d/('profiles/x11-'+'-'.join(binary)+'.csv'),'w')
cw=csv.writer(out)
cw.writerow(['trial','tag','fixture','preview_us','present_us','elapsed_us','key_cpu_us','hwm','rss','anon','scrolled','resized','pixels'])
rng=random.Random(486)
for i in range(repeats):
 for f in ['kitchen-sink','httpforever','images']:
  trial=list(binary)
  rng.shuffle(trial)
  for tag in trial:
   start=time.perf_counter_ns()
   app=sp.Popen([d/'price'/tag,'--x11',Path('fixtures/'+f+'.html').resolve().as_uri()],env=dict(os.environ,STELE_X11_STATS="1",M33_MEMINFO=str(d/'small-memory.txt')),stderr=sp.PIPE,stdout=sp.DEVNULL,bufsize=0)
   try:
    prev,elapsed,y=wait(lambda y:True)
    final=(time.perf_counter_ns()-start)//1000
    win=x('search','--name','^stele$').splitlines()[-1]
    x('windowfocus',win)
    def size():
     vals=dict(l.split('=',1) for l in x('getwindowgeometry','--shell',win).splitlines())
     return int(vals['WIDTH']),int(vals['HEIGHT'])
    w,h=size()
    before=snap('initial')
    peak=mem()
    x('windowsize','--sync',win,640,420)
    w,h=size()
    wait(lambda y:y==0)
    x('mousemove','--window',win,100,180,'click','5')
    if f != 'images':wait(lambda y:y>0)
    time.sleep(.12)
    scrolled=snap('wheel')
    x('mousemove','--window',win,236,12,'click',1)
    time.sleep(.1)
    def cpu():
     return sum(map(int,Path('/proc/'+str(app.pid)+'/stat').read_text().split()[13:15]))
    k=cpu()
    x('type','--delay','15','abcdefghijklmn')
    time.sleep(.42)
    used=(cpu()-k)*1000000//os.sysconf('SC_CLK_TCK')
    after=snap('edit')
    peak=[max(a,b) for a,b in zip(peak,mem())]
    print(i,tag,f,prev,elapsed,peak,used,before,scrolled,after,flush=True)
    cw.writerow([i,tag,f,prev,elapsed,final,used,*peak,before,scrolled,after]);out.flush()
   finally:
    app.terminate()
    app.wait(timeout=4)
    time.sleep(.05)
