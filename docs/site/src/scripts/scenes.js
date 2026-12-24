// The scenes of ownwing.app's home. Every drawing comes from flock.js; here they are only placed.
// A scene is drawn finished: motion.js decides where things start.
import Flock from './flock.js';
export default (()=>{
const F=Flock,{p,f,l,o,at,T,size,card,k,w,b,d,lb,m,y,g,k2,APP}=F;
const G=(cls,s,a='')=>`<g class="${cls}" ${a}>${s}</g>`,put=(x,yy,z,draw,fl=1)=>`<g transform="translate(${x} ${yy}) scale(${fl} 1)">${size(z,draw)}</g>`;
const svg=(vb,s,label,cls='')=>`<svg viewBox="${vb}" class="${cls}" ${label?`role="img" aria-label="${label}"`:'aria-hidden="true"'}>${s}</svg>`;
const drift=(x,yy,z,n)=>at(x,yy,G('drift d'+n,F.cloud(0,0,z)));

// GROUND: where the ground lies in each scene, in the scene's units
const GROUND={hero:ph=>ph?640:760,rent:()=>846,moving:ph=>ph?930:700,plumbing:ph=>ph?728:656,make:()=>728,street:()=>352,start:ph=>ph?372:372};
const HERO=ph=>{const g0=GROUND.hero(ph)+14;return{O:ph?[133,g0,.47]:[752,g0,.6],H:ph?[492,g0,1]:[1184,g0,1.2]}};
// where the house's chimney is in the hero, for the page to keep it clear of the bar
const chimney=ph=>{const[x,yy,z]=HERO(ph).H;return[x-168*z,yy-428*z]};
const hero=ph=>{const{O,H}=HERO(ph);
 return svg(ph?'0 20 800 640':'0 0 1600 1180',(ph?drift(120,120,.8,1)+drift(730,190,.6,2):drift(1500,250,.9,2))
 +put(...H,()=>F.house())+put(H[0]+F.LEDGE[0]*H[2],H[1]+F.LEDGE[1]*H[2]+4,.42,()=>G('luna',F.luna()),-1)
 +G('perched',put(...O,()=>F.owen({hold:1})))+G('arriving',put(O[0],O[1]-150*O[2]/.62,O[2],()=>F.fly())),'Owen holds his key up to the door of the OwnWing house, Luna on the roof','scene')};

const rent=()=>{const rows=['Photos','Files','Notes','Calendar'],row=i=>T(rows[i%4],-38,0,18,k,'start')+l('M-38 12H38',g,3);
 const paper=G('unroll',p('M-52 0H52V640L39 628L26 640L13 628L0 640L-13 628L-26 640L-39 628L-52 640Z')+T('RENT',0,66,32)+[...Array(11)].map((_,i)=>at(0,118+i*46,row(i))).join(''));
 return svg('0 0 860 880',put(300,860,1.45,()=>G('rattle r1',F.box()))+put(560,860,1.45,()=>G('rattle r2',F.box()))+put(400,694,1.45,()=>G('rattle r3',F.box()))
 +`<clipPath id="roll"><rect x="-70" y="8" width="140" height="700"/></clipPath>`+put(420,528,.95,()=>F.magnus({paper:`<g clip-path="url(#roll)">${paper}</g>`}))+'','Magnus the magpie on a stack of locked boxes, holding a very long rent bill')};

const moving=ph=>{const B=ph?[210,930,.78]:[350,700,1],H=ph?[330,560,1.06]:[1050,700,1.2],mouth=[B[0]+215*B[2],B[1]-290*B[2]];
 const loads=F.ROOMS.map((q,i)=>{const[x,yy]=F.spot(q),X=H[0]+H[2]*x,Y=H[1]+H[2]*yy;return at(n(X),n(Y),G('load',size(H[2],()=>F.room(q)),`data-x="${n(mouth[0]+(i-2)*14-X)}" data-y="${n(mouth[1]-Y)}"`))}).join('');
 return svg(ph?'0 0 700 960':'0 0 1600 760',(ph?drift(80,120,.6,1)+drift(620,90,.5,2):drift(150,120,.7,2)+drift(1510,110,.6,3))
 +(ph?`<path d="M-20 556H720V640C560 610 180 600 -20 660Z" fill="${lb}"/>`:'')+put(...H,()=>F.house({lit:false}))+G('bill',put(...B,()=>F.bill()))+loads+G('cheer',put(ph?620:1530,ph?920:716,ph?.5:.56,()=>F.poses.cheer(),-1)),'Bill the pelican empties his beak, and each app lights a window of the house')};
const n=v=>+v.toFixed(1);

const BR=['Sign-in','Users','Backups','HTTPS','Sync','Phone app'];
const plumbing=ph=>{const W=ph?640:1200,bw=ph?200:180,x0=ph?20:60,yy=ph?560:548,h=62;
 const spot=i=>ph?[x0+i%3*bw,yy+(i/3|0)*h]:[x0+i*bw,yy],piles=ph?[112,320,528]:[250,600,950],lean=[[-2,-4],[2,5],[-1,-3],[3,6],[-2,-5],[2,3]];
 const base=yy+(ph?2:1)*h,floor=base+58;
 const bricks=piles.map((P,q)=>BR.map((t,i)=>{const[x,Y]=spot(i),X=P-bw/2+lean[(i+q)%6][1]*(ph?1:2),YY=floor-52-i*54;return at(x,Y,G('brick',`<rect class="face" width="${bw}" height="${h}" rx="4" fill="${b}"/><text x="${bw/2}" y="${h/2+8}" font-family="Gabarito,sans-serif" font-weight="800" font-size="24" text-anchor="middle" fill="${w}">${t}</text>`,`data-x="${n(X-x)}" data-y="${n(YY-Y)}" data-r="${lean[(i+q)%6][0]}" data-i="${i}"`))}).join('')).join('');
 const apps=['cal','note','photo','file','food','todo','timer'],cz=ph?1:1.6,gap=64*cz,cx=ph?186:360;
 const cards=apps.map((a,i)=>{const X=cx+i*gap,Y=yy-37*cz-3,P=[2,3,4].indexOf(i);return at(X,Y,G(P<0?'late':'early',size(cz,()=>at(-32,-37,card(a))),P<0?'':`data-x="${n(piles[P]-X)}" data-y="${n(floor-52-5*54-37*cz-4-Y)}"`))}).join('');
 return svg(`0 ${ph?130:90} ${W} ${ph?640:590}`,bricks+G('bar',at(x0,base,`<rect width="${W-2*x0}" height="56" fill="${k}"/>`+T('OwnWing',(W-2*x0)/2,38,30,w)))+cards+G('owenland',put(ph?84:160,yy-3,ph?.36:.52,()=>F.owen())),'Three piles of plumbing become one foundation that carries every app')};

const rooms={
 photo:()=>svg('30 14 600 300',`<clipPath id="pc"><rect x="150" y="34" width="460" height="262" rx="14"/></clipPath><g clip-path="url(#pc)"><rect x="150" y="34" width="460" height="262" fill="${m}"/>${at(470,150,G('sun',o(0,0,44,y,5)))}${drift(270,90,.5,1)}${p('M90 330L270 150L370 250L430 200L640 330Z',w)}${at(0,190,G('cross',put(0,0,.26,()=>F.fly({hold:0}))))}</g>${`<rect x="150" y="34" width="460" height="262" rx="14" fill="none" stroke="${k}" stroke-width="6"/>`}${at(96,296,put(0,0,.34,()=>G('hop h1',F.owen({eye:'up'}))))}`),
 file:()=>svg('0 0 380 330',p('M70 100H160L186 130H310V280H70Z',d)+['note','photo','cal'].map((a,i)=>at(96+i*66,64,G('drop q'+i,size(.95,()=>card(a))))).join('')+p('M54 160H326L306 292H74Z',b)+l('M100 262H190',w,5)),
 cal:()=>svg('0 0 380 330',p('M66 52H314V290H66Z')+p('M66 52H314V104H66Z',k)+[118,190,262].map(x=>l(`M${x} 36V66`,k,8)).join('')+[...Array(15)].map((_,i)=>o(100+i%5*45,146+(i/5|0)*50,7,g)).join('')+at(100,146,G('today',o(0,0,19,'none',6,APP.cal)))),
 todo:()=>svg('0 0 380 330',[0,1,2].map(i=>at(64,60+i*80,p('M0 0H54V54H0Z')+`<path class="tick t${i}" pathLength="1" d="M10 28L23 41L46 10" fill="none" stroke="${k}" stroke-width="9" stroke-linecap="round" stroke-linejoin="round"/>`+l(`M84 27H${[240,190,220][i]}`,k,9))).join('')),
 who:()=>svg('0 0 380 330',[[100,150,()=>put(-62,212,.72,()=>F.owen()),lb],[282,150,()=>put(62,196,.72,()=>F.mabel(),-1),m],[190,262,()=>put(-62,212,.72,()=>F.tap()),w]].map(([x,yy,draw,c],i)=>`<clipPath id="fc${i}"><circle r="72"/></clipPath>`+at(x,yy-24,G('nod n'+i,o(0,0,72,c)+`<g clip-path="url(#fc${i})">${draw()}</g>`+o(0,0,72,'none',5)))).join('')),
 note:()=>svg('0 0 380 250',p('M30 20H350V230H30Z')+[92,152,212].map(x=>l(`M54 ${x}H326`,m,4)).join('')+['Plant tomatoes','Call Grandma'].map((t,i)=>`<clipPath id="wr${i}"><rect class="write w${i}" x="50" y="${46+i*60}" width="280" height="56"/></clipPath><g clip-path="url(#wr${i})">${T(t,56,83+i*60,36,k,'start')}</g>`).join('')+at(60,86,G('quill',at(0,0,F.petal(d,130),38)+l('M0 0L-8 12',k,6))))};

// the apps section's own house, seen from the front: its windows hold the apps, so the page builds the walls and this draws
// the roof to their width: a long roof, a gable in the middle with the keyhole window, a chimney
const eaves=(W,H,E)=>{const c=W/2,gw=Math.min(W*.27,190),gy=H-8,s=Math.min(1,H/190),r=v=>+v.toFixed(1),rh=H*.42,cx=W*.15,cw=58*s;
 const gable=(x,yy)=>`M${r(c-gw-x)} ${gy}L${r(c-14)} ${r(yy+8)}Q${c} ${yy-3} ${r(c+14)} ${r(yy+8)}L${r(c+gw+x)} ${gy}Z`;
 return`<svg viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" aria-hidden="true">`+[0,1,2].map(i=>at(cx+cw/2,H*.24,o(0,0,(10+i*2)*s,w,4),0,'smoke s'+i)).join('')
 +p(`M${cx} ${rh+20}V${H*.16}H${r(cx+cw)}V${rh+20}Z`)+p(F.round4(r(cx-8*s),r(H*.1),r(cw+16*s),r(18*s),5),k2)
 +p(`M${-E} ${H-12}L${r(W*.045)} ${r(rh+10)}Q${r(W*.055)} ${rh} ${r(W*.075)} ${rh}H${r(W*.925)}Q${r(W*.945)} ${rh} ${r(W*.955)} ${r(rh+10)}L${W+E} ${H-12}Q${W+E+2} ${H-3} ${W+E-8} ${H-3}H${8-E}Q${-E-2} ${H-3} ${-E} ${H-12}Z`,b)
 +[.12,.2,.28,.74,.82,.9].map((v,i)=>l(`M${r(W*v-14*s)} ${r(H*(i%2?.62:.78))}q${r(14*s)} ${r(11*s)} ${r(28*s)} 0`,d,4.5)).join('')
 +p(gable(30*s,3),b)+p(`M${r(c-gw+12*s)} ${H-3}L${c} ${r(H*.27)}L${r(c+gw-12*s)} ${H-3}Z`)+at(c,H*.68,size(1.15*s,()=>o(0,0,26,y,5)+o(0,-6,8.5,k)+f('M-4 -4H4L8.5 15H-8.5Z')))+'</svg>'};
const door=()=>`<svg viewBox="-70 -150 140 156" aria-hidden="true">`+p('M-46 -8V-98A46 46 0 0 1 46 -98V-8Z',k2)+at(-46,-8,p('M0 0V-90A46 46 0 0 1 92 -90V0Z',y)+l('M20 -12V-86A26 26 0 0 1 72 -86V-12',F.y2,4)+o(74,-52,5.5,k),0,'door')+p(F.round4(-64,-11,128,15,5),m)+'</svg>';
const perch=()=>svg('-270 -470 540 474',F.poses.cheer(),'');
// Owen by himself, for the page to fly about: his feet on the last line, his beak at the right edge
const fetch=()=>svg('-222 -404 436 412',F.owen(),'');

// Tap's hammer lands on the frame of the open window. HIT is how far his wing turns to strike it
const TX=390,TZ=1.4,HIT=52,OPEN=F.spot('open');
const tap=()=>svg('40 126 1190 634',put(TX,740,TZ,()=>F.house())+`<g id="tower"></g>`+G('tapper',put(1000,740,.85,()=>F.tap(),-1)+G('chips',[[26,-34],[40,-8],[12,-52]].map(([x,yy])=>l(`M752 640l${x} ${yy}`,k,5)).join(''))),'Tap the woodpecker hammers a new app into the open window of the house');
// the new app: a lit window with its first letter
const fitted=color=>`<g transform="translate(${TX} 740)">`+size(TZ,()=>at(...OPEN,G('fresh',F.pane(F.WIN.open,color,T('',0,12,34).replace('<text','<text class="ini"')))))+'</g>';

const street=ph=>{const N=ph?3:5,s=ph?.5:.6,step=ph?270:330;return svg(ph?'0 0 800 400':'0 0 1640 400',[...Array(N)].map((_,i)=>put((ph?118:142)+i*step,366,s,()=>F.house({app:'timer'}))).join('')+G('postie',put(ph?430:600,ph?120:96,ph?.34:.36,()=>F.fly({c:lb,wc:b,load:size(1.5,()=>at(-20,-10,card('timer')))}))),'A chick carries one app down the street, and it lights a window in every house')};

const night=()=>svg('0 0 420 330',put(210,322,.8,()=>F.luna()),'Luna the owl with her lantern');
const family=()=>svg('-300 -300 760 310',put(0,0,.8,()=>G('hop h1',F.mabel()))+put(230,0,.8,()=>G('hop h2',F.chick(0,.42)))+put(-250,0,.8,()=>G('hop h3',F.chick(0,.34,'happy'))),'Mabel and the chicks, each with a key');
const gathered=ph=>svg(ph?'0 60 800 330':'0 60 1400 330',(ph?[[120,.4,F.luna,1],[290,.42,()=>F.owen({eye:'happy',open:1}),1],[455,.36,F.mabel,-1],[585,.42,()=>F.chick(0,.42),-1],[700,.38,F.tap,-1]]:[[130,.52,F.bill,1],[415,.5,F.luna,1],[620,.58,()=>F.owen({eye:'happy',open:1}),1],[870,.48,F.mabel,-1],[1010,.5,()=>F.chick(0,.42),-1],[1090,.5,()=>F.chick(0,.34,'happy'),-1],[1275,.5,F.tap,-1]]).map(([x,z,draw,fl])=>at(x,386,G('lands',put(0,0,z,()=>draw(),fl)))).join(''),'The whole flock, side by side');
const leaving=()=>svg('-330 -450 760 460',put(0,0,.9,()=>F.magnus())+put(330,0,.9,()=>F.box()),'Magnus with his box');
const feather=()=>svg('-40 -110 80 120',F.petal(b,100));
return{eaves,door,perch,fetch,hero,chimney,rent,moving,plumbing,rooms,tap,fitted,HIT,street,night,family,gathered,GROUND,leaving,key:()=>svg('-6 -114 328 120',F.key()),feather};
})();
