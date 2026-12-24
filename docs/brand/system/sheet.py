# python3 sheet.py <folder> <out.png> <height> <file>…: puts pictures side by side
import sys
from PIL import Image
d,o,h,*f=sys.argv[1:];h=int(h);m=[Image.open(f'{d}/{x}.png').convert('RGB') for x in f];m=[i.resize((round(i.width*h/i.height),h),Image.LANCZOS) for i in m]
s=Image.new('RGB',(sum(i.width+16 for i in m)+16,h+32),'#8a8a8a');x=16
for i in m:s.paste(i,(x,16));x+=i.width+16
s.save(o)
