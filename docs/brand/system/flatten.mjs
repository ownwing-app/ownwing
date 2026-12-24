// Turns one of our drawings (paths, circles, rects, groups, clips) into a flat list of shapes whose paths use
// only M L C Q Z in absolute numbers, so SwiftUI, Android's vectors and an SF Symbol draw the same thing.
const I=[1,0,0,1,0,0],mul=(a,b)=>[a[0]*b[0]+a[2]*b[1],a[1]*b[0]+a[3]*b[1],a[0]*b[2]+a[2]*b[3],a[1]*b[2]+a[3]*b[3],a[0]*b[4]+a[2]*b[5]+a[4],a[1]*b[4]+a[3]*b[5]+a[5]];
const matrix=t=>[...(t??'').matchAll(/(\w+)\(([^)]*)\)/g)].reduce((m,[,f,v])=>{const n=v.trim().split(/[\s,]+/).map(Number),r=n[0]*Math.PI/180,c=Math.cos(r),s=Math.sin(r);
 const one=f==='translate'?[1,0,0,1,n[0],n[1]??0]:f==='scale'?[n[0],0,0,n[1]??n[0],0,0]:f==='rotate'?(n.length>1?mul(mul([1,0,0,1,n[1],n[2]],[c,s,-s,c,0,0]),[1,0,0,1,-n[1],-n[2]]):[c,s,-s,c,0,0]):n;return mul(m,one)},I);
const num=v=>+v.toFixed(2);
// an SVG arc as cubic curves
const arc=(x1,y1,rx,ry,deg,large,sweep,x2,y2)=>{if(!rx||!ry)return[[x1,y1,x2,y2,x2,y2]];const p=deg*Math.PI/180,c=Math.cos(p),s=Math.sin(p),dx=(x1-x2)/2,dy=(y1-y2)/2,x=c*dx+s*dy,y=-s*dx+c*dy;rx=Math.abs(rx);ry=Math.abs(ry);
 const l=x*x/rx/rx+y*y/ry/ry;if(l>1){rx*=Math.sqrt(l);ry*=Math.sqrt(l)}const q=Math.sqrt(Math.max(0,(rx*rx*ry*ry-rx*rx*y*y-ry*ry*x*x)/(rx*rx*y*y+ry*ry*x*x)))*(large===sweep?-1:1),cx=q*rx*y/ry,cy=-q*ry*x/rx,X=c*cx-s*cy+(x1+x2)/2,Y=s*cx+c*cy+(y1+y2)/2;
 const a=Math.atan2((y-cy)/ry,(x-cx)/rx);let d=Math.atan2((-y-cy)/ry,(-x-cx)/rx)-a;if(sweep&&d<0)d+=2*Math.PI;if(!sweep&&d>0)d-=2*Math.PI;const n=Math.ceil(Math.abs(d)/(Math.PI/2)-1e-6),h=d/n,k=4/3*Math.tan(h/4),at=(u,v)=>[X+rx*u*c-ry*v*s,Y+rx*u*s+ry*v*c],out=[];
 for(let i=0;i<n;i++){const t=a+i*h,z=t+h;out.push([...at(Math.cos(t)-k*Math.sin(t),Math.sin(t)+k*Math.cos(t)),...at(Math.cos(z)+k*Math.sin(z),Math.sin(z)-k*Math.cos(z)),...at(Math.cos(z),Math.sin(z))])}return out};
const ARGS={M:2,L:2,H:1,V:1,C:6,S:4,Q:4,T:2,A:7,Z:0};
export const absolute=(d,m=I)=>{const out=[],T=(x,y)=>`${num(m[0]*x+m[2]*y+m[4])} ${num(m[1]*x+m[3]*y+m[5])}`;let x=0,y=0,sx=0,sy=0,cx,cy,last='';
 for(const[,c,rest]of d.matchAll(/([a-zA-Z])([^a-zA-Z]*)/g)){const U=c.toUpperCase(),rel=c!==U,n=[];
  if(U==='A'){const r=/\s*,?\s*(-?[\d.]+)[\s,]+(-?[\d.]+)[\s,]+(-?[\d.]+)[\s,]+([01])[\s,]*([01])[\s,]*(-?\d*\.?\d+)[\s,]*(-?\d*\.?\d+)/y;let q;while((q=r.exec(rest)))n.push(...q.slice(1).map(Number))}else n.push(...(rest.match(/-?(?:\d+\.?\d*|\.\d+)/g)??[]).map(Number));
  const k=ARGS[U];if(k===undefined)throw new Error('path '+c);if(!k){out.push('Z');x=sx;y=sy;last='Z';continue}
  for(let i=0;i<n.length;i+=k){const a=n.slice(i,i+k),X=v=>rel?v+x:v,Y=v=>rel?v+y:v;let cmd=U==='M'&&i?'L':U;
   if(cmd==='M'){x=X(a[0]);y=Y(a[1]);sx=x;sy=y;out.push('M'+T(x,y))}
   else if(cmd==='L'||cmd==='H'||cmd==='V'){const nx=cmd==='V'?x:X(a[0]),ny=cmd==='V'?Y(a[0]):cmd==='H'?y:Y(a[1]);x=nx;y=ny;out.push('L'+T(x,y))}
   else if(cmd==='C'||cmd==='S'){const s=cmd==='S',p=s?(/[CS]/.test(last)?[2*x-cx,2*y-cy]:[x,y]):[X(a[0]),Y(a[1])],o=s?0:2,q=[X(a[o]),Y(a[o+1])],e=[X(a[o+2]),Y(a[o+3])];out.push(`C${T(...p)} ${T(...q)} ${T(...e)}`);[cx,cy]=q;[x,y]=e}
   else if(cmd==='Q'||cmd==='T'){const p=cmd==='T'?(/[QT]/.test(last)?[2*x-cx,2*y-cy]:[x,y]):[X(a[0]),Y(a[1])],o=cmd==='T'?0:2,e=[X(a[o]),Y(a[o+1])];out.push(`Q${T(...p)} ${T(...e)}`);[cx,cy]=p;[x,y]=e}
   else if(cmd==='A'){const e=[X(a[5]),Y(a[6])];for(const s of arc(x,y,a[0],a[1],a[2],a[3],a[4],...e))out.push(`C${T(s[0],s[1])} ${T(s[2],s[3])} ${T(s[4],s[5])}`);[x,y]=e}
   last=cmd}}
 return out.join('')};
const round=(x,y,w,h,r)=>r?`M${x+r} ${y}H${x+w-r}A${r} ${r} 0 0 1 ${x+w} ${y+r}V${y+h-r}A${r} ${r} 0 0 1 ${x+w-r} ${y+h}H${x+r}A${r} ${r} 0 0 1 ${x} ${y+h-r}V${y+r}A${r} ${r} 0 0 1 ${x+r} ${y}Z`:`M${x} ${y}H${x+w}V${y+h}H${x}Z`;
const outline=(tag,a)=>{const n=k=>+(a[k]??0);if(tag==='path')return a.d;if(tag==='rect')return round(n('x'),n('y'),n('width'),n('height'),n('rx'));const rx=tag==='circle'?n('r'):n('rx'),ry=tag==='circle'?n('r'):n('ry'),x=n('cx'),y=n('cy');return`M${x-rx} ${y}A${rx} ${ry} 0 1 1 ${x+rx} ${y}A${rx} ${ry} 0 1 1 ${x-rx} ${y}Z`};
const full=c=>c==='#fff'?'#FFFFFF':c.toUpperCase();
// a dotted line, as its dots
const dots=(d,gap,r)=>{const out=[];let x=0,y=0,left=0;const go=(a,b)=>{const L=Math.hypot(a-x,b-y);let t=left;for(;t<=L;t+=gap)out.push([x+(a-x)*t/(L||1),y+(b-y)*t/(L||1)]);left=t-L;x=a;y=b};let sx=0,sy=0;
 for(const[,c,v]of d.matchAll(/([MLCQZ])([^MLCQZ]*)/g)){const n=v.split(' ').map(Number);if(c==='M'){[x,y]=[sx,sy]=n;left=0}else if(c==='L')go(...n);else if(c==='Z')go(sx,sy);else{const[a,b]=[x,y];for(let i=1;i<=12;i++){const t=i/12,u=1-t;c==='C'?go(u**3*a+3*u*u*t*n[0]+3*u*t*t*n[2]+t**3*n[4],u**3*b+3*u*u*t*n[1]+3*u*t*t*n[3]+t**3*n[5]):go(u*u*a+2*u*t*n[0]+t*t*n[2],u*u*b+2*u*t*n[1]+t*t*n[3])}}}
 return out.map(([a,b])=>absolute(outline('circle',{cx:num(a),cy:num(b),r}))).join('')};
/** [{d, fill, stroke, width, even, clip, part, x, y}]: part is the moving piece it belongs to, (x, y) its joint */
export const flatten=s=>{const out=[],clips={},stack=[{m:I}];let clip=null;
 for(const[,end,tag,attr]of s.matchAll(/<(\/?)(\w+)((?:\s+[\w:-]+="[^"]*")*)\s*\/?>/g)){const a=Object.fromEntries([...attr.matchAll(/([\w:-]+)="([^"]*)"/g)].map(q=>[q[1],q[2]])),top=stack.at(-1);
  if(tag==='clipPath'){clip=end?null:a.id;continue}if(tag==='text'||tag==='svg')continue;
  if(tag==='g'){if(end){stack.pop();continue}const m=mul(top.m,matrix(a.transform)),st={...top,m};if(a.class){st.part=a.class.split(' ')[0];st.x=num(m[4]);st.y=num(m[5])}const u=a['clip-path']?.match(/#([^)]+)/)?.[1];if(u)st.clip=clips[u];stack.push(st);continue}
  if(end)continue;const m=mul(top.m,matrix(a.transform)),d=absolute(outline(tag,a),m);
  // an eye closes about its own middle, wherever its group stands
  if(top.part==='eye'&&!top.eye&&a.cx){const x=+a.cx,y=+a.cy;top.eye=true;top.x=num(m[0]*x+m[2]*y+m[4]);top.y=num(m[1]*x+m[3]*y+m[5])}
 if(clip){clips[clip]=d;continue}
  const fill=a.fill&&a.fill!=='none'?full(a.fill):null,stroke=a.stroke&&a.stroke!=='none'?full(a.stroke):null;if(!fill&&!stroke)continue;
  const z=Math.sqrt(Math.abs(m[0]*m[3]-m[1]*m[2]));if(a['stroke-dasharray']){out.push({d:dots(d,+a['stroke-dasharray'].split(' ')[1]*z,num(+a['stroke-width']*z/2)),fill:stroke,stroke:null,width:0,dots:true,clip:top.clip,part:top.part,x:top.x,y:top.y});continue}
  out.push({d,fill,stroke,width:stroke?num(+(a['stroke-width']??1)*Math.sqrt(Math.abs(m[0]*m[3]-m[1]*m[2]))):0,even:a['fill-rule']==='evenodd',clip:top.clip,part:top.part,x:top.x,y:top.y})}
 return out};
/** the same list as SVG, to compare it with the drawing it came from */
export const back=(list,vb)=>`<svg xmlns="http://www.w3.org/2000/svg" viewBox="${vb}">${list.map((l,i)=>(l.clip?`<clipPath id="b${i}"><path d="${l.clip}"/></clipPath>`:'')+`<path d="${l.d}" fill="${l.fill??'none'}"${l.even?' fill-rule="evenodd"':''}${l.stroke?` stroke="${l.stroke}" stroke-width="${l.width}" stroke-linejoin="round" stroke-linecap="round"`:''}${l.clip?` clip-path="url(#b${i})"`:''}/>`).join('')}</svg>`;
// a long row of dots in pieces: Android draws many short paths faster than one long one
const short=l=>l.dots?l.d.match(/(?:M[^M]*){1,4}/g).map(d=>({...l,d})):[l];
/** an Android vector drawable */
export const android=(list,[x,y,w,h],{dp=w,scale=1,note=''}={})=>{const P=(l,t='')=>`<path android:pathData="${l.d}"${l.fill?` android:fillColor="${t||l.fill}"`:''}${l.even?' android:fillType="evenOdd"':''}${l.stroke?` android:strokeColor="${t||l.stroke}" android:strokeWidth="${l.width}" android:strokeLineCap="round" android:strokeLineJoin="round"`:''} />`,z=scale!==1;
 return`<?xml version="1.0" encoding="utf-8"?>\n<!-- Generated by docs/brand/system/assets.mjs${note}: don't edit. -->\n<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="${num(dp)}dp" android:height="${num(dp*h/w)}dp" android:viewportWidth="${w}" android:viewportHeight="${h}">\n  <group android:translateX="${num(z?w/2*(1-scale)-x*scale:-x)}" android:translateY="${num(z?h/2*(1-scale)-y*scale:-y)}"${z?` android:scaleX="${scale}" android:scaleY="${scale}"`:''}>\n${list.flatMap(short).map(l=>l.clip?`    <group><clip-path android:pathData="${l.clip}" />${P(l)}</group>`:'    '+P(l)).join('\n')}\n  </group>\n</vector>\n`};
/** one shape a line, for OwnWingUI's Drawing: fill|stroke|width|rule|part|x|y|clip|path */
export const swift=list=>list.map(l=>[l.fill?.slice(1)??'',l.stroke?.slice(1)??'',l.width||'',l.even?'e':'',l.part??'',l.part?l.x:'',l.part?l.y:'',l.clip??'',l.d].join('|')).join('\n');
