# python3 contact.py <folder> <out.png> <width> <theme>: every preview in one picture
import sys,glob,os
from PIL import Image
d,o,W,t=sys.argv[1:];W=int(W);F=sorted(glob.glob(f'{d}/*-{t}.png'));cols=[[],[],[]];H=[0,0,0]
for f in F:
    i=Image.open(f).convert('RGB');i=i.resize((W,round(i.height*W/i.width)),Image.LANCZOS);k=H.index(min(H));cols[k].append((i,H[k]));H[k]+=i.height+10
s=Image.new('RGB',(3*(W+10),max(H)),'#c33')
for k,c in enumerate(cols):
    for i,y in c:s.paste(i,(k*(W+10),y))
s.save(o)
