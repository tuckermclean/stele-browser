from pathlib import Path
import sys,statistics as st,csv
d=Path(__file__).parent
for label in sys.argv[1:]:
 path=d/'profiles'/('vs-'+label+'.csv')
 r=list(csv.DictReader(path.open()))
 tags=label.split('-')
 cases=list(dict.fromkeys((row['mode'],row['fixture']) for row in r))
 for mode,case in sorted(cases):
  summary=[]
  for tag in tags:
   data=[list(map(int,[a['wall_us'],int(a['user_us'])+int(a['system_us']),a['rss_kib']])) for a in r if a['name']==tag and a['mode']==mode and a['fixture']==case]
   if not data:break
   wall,cpu,mem=(st.median(v) for v in zip(*data))
   summary.append(f"{wall/1000:.2f} / {cpu/1000:.2f} / {mem:.0f}")
  print(mode,case,*summary,sep=' | ')
