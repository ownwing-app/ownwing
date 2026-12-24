# python3 rows.py <folder> <out.png> <height> <theme> <screen>…: web, iPhone and Android in a row per screen
import sys
from PIL import Image
d,o,h,t,*n=sys.argv[1:];h=int(h);R=[[ (lambda i:i.resize((round(i.width*h/i.height),h),Image.LANCZOS))(Image.open(f'{d}/{k}-{y}-{t}.png').convert('RGB')) for y in('web','ios','android')] for k in n]
s=Image.new('RGB',(max(sum(i.width+12 for i in r) for r in R),len(R)*(h+12)),'#888')
for j,r in enumerate(R):
    x=0
    for i in r:s.paste(i,(x,j*(h+12)));x+=i.width+12
s.save(o)
