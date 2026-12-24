// OwnWing's flock, the round look. Every character is plain SVG standing on (0,0), seen from the side, facing right.
// Everything is drawn once here and only moved, turned or resized: never redraw a key, a wing, a window or a
// cloud somewhere else. size() keeps the outline even when a drawing is made smaller or bigger.
// Parts a video or page can move carry a class, on a group of their own whose (0,0) is the joint:
// .wing .eye .key .prop .tail .cloud .win .door .paper .smoke
const Flock=(()=>{
const k='#14183D',k2='#323B78',w='#fff',b='#3B6CFF',d='#2347D9',lb='#A9C4FF',m='#DCE6FF',y='#FFC83D',g='#C8CDDC',APP={photo:'#FF7FA8',file:'#36A9FF',cal:'#FF6152',note:'#9A7BFF',todo:'#2DBE8D',who:'#17B8C4',food:'#FF9A3D',timer:'#EE5596'};
let Z=1,S=1;const size=(z,draw)=>{const was=[Z,S];S*=z;Z=S**-.55;const out=`<g transform="scale(${z})">${draw()}</g>`;[Z,S]=was;return out};
const p=(a,f=w,s=5)=>`<path d="${a}" fill="${f}" stroke="${k}" stroke-width="${s*Z}" stroke-linejoin="round" stroke-linecap="round"/>`,f=(a,c=k)=>`<path d="${a}" fill="${c}"/>`,l=(a,c=k,s=4)=>`<path d="${a}" fill="none" stroke="${c}" stroke-width="${s*Z}" stroke-linejoin="round" stroke-linecap="round"/>`;
const o=(x,yy,r,c=w,s=0,q=k)=>`<circle cx="${x}" cy="${yy}" r="${r}" fill="${c}" ${s?`stroke="${q}" stroke-width="${s*Z}"`:''}/>`,at=(x,yy,s,r=0,cls='',z=1,zx=z)=>`<g transform="translate(${x} ${yy}) rotate(${r}) scale(${zx} ${z})">${cls?`<g class="${cls}">${s}</g>`:s}</g>`;
const T=(s,x,yy,z,c=k,a='middle')=>`<text x="${x}" y="${yy}" font-family="Gabarito,sans-serif" font-weight="800" font-size="${z}" text-anchor="${a}" fill="${c}">${s}</text>`;
let id=0;const n1=v=>+v.toFixed(1);
// a round body, and what is painted on it stays inside its outline
const egg=(W,H,B=-30)=>{const t=B-H;return`M0 ${t}C${n1(W*.66)} ${t} ${W} ${n1(t+H*.3)} ${W} ${n1(t+H*.58)}C${W} ${n1(t+H*.86)} ${n1(W*.6)} ${B} 0 ${B}C${n1(-W*.6)} ${B} ${-W} ${n1(t+H*.86)} ${-W} ${n1(t+H*.58)}C${-W} ${n1(t+H*.3)} ${n1(-W*.66)} ${t} 0 ${t}Z`};
const body=(a,c,inner='')=>{const i='fl'+id++;return`<clipPath id="${i}"><path d="${a}"/></clipPath>${f(a,c)}<g clip-path="url(#${i})">${inner}</g>${p(a,'none')}`};
const eye=(x,yy,q='open',r=17)=>q==='shut'?l(`M${x-r} ${yy}q${r} ${r*.9} ${r*2} 0`,k,5.5):q==='happy'?l(`M${x-r} ${yy+5}q${r} ${-r*1.3} ${r*2} 0`,k,5.5):`<g class="eye">${o(x,yy,r,k)}${o(x+r*.36,yy-(q==='up'?r*.5:r*.36),n1(r*.34))}</g>`;
// the shared side view: head, breast and back in one line, and the pale front inside it
const SIL='M44 -364C112 -364 150 -318 151 -264C152 -234 178 -202 178 -146C178 -72 104 -28 12 -28C-84 -28 -160 -74 -170 -130C-150 -190 -84 -212 -54 -270C-34 -330 -6 -364 44 -364Z';
const FRONT='M200 -250C160 -262 150 -312 100 -312C54 -312 36 -272 30 -228C22 -176 -40 -150 -70 -100C-90 -56 -60 0 0 10H210Z';
// a songbird's beak: two halves, the lower one drops when it sings
const beak=(open=0)=>open?f('M132 -262C144 -256 160 -246 188 -222C168 -220 146 -224 134 -232Z')+f('M134 -286C164 -294 198 -286 220 -272C196 -264 164 -258 134 -254C128 -266 128 -276 134 -286Z'):f('M134 -284C164 -290 196 -274 214 -252C190 -241 162 -232 138 -233C128 -248 128 -270 134 -284Z')+l('M152 -258C168 -257 182 -255 194 -252',w,2.5);
const legs=(xs,c=k,h=34)=>xs.map(x=>l(`M${x} ${-h}V-8M${x-16} -2q8 -9 16 0q8 -9 16 0`,c,7)).join('');
const ticks=a=>a.map(([x,yy])=>l(`M${x-8} ${yy}q8 9 16 0`,k,3.5)).join('');
// wings: folded at the side or raised. Things are carried in the beak or on a belt, never in a hand
const side=(c=d,q=w,more='')=>p('M6 -212C-62 -214 -124 -164 -196 -70C-172 -66 -150 -68 -132 -74C-118 -62 -98 -60 -80 -68C-64 -58 -42 -62 -28 -76C-6 -76 14 -92 24 -114C46 -154 42 -204 6 -212Z',c)+l('M-132 -74C-106 -90 -84 -108 -66 -128M-80 -68C-58 -82 -40 -100 -26 -120M-28 -76C-14 -88 -4 -102 4 -118',q,3.5)+more;
const up=(c=d,q=w)=>p('M0 -18C-38 -80 -100 -140 -184 -164C-196 -148 -194 -132 -186 -122C-200 -110 -198 -92 -186 -82C-192 -68 -184 -52 -170 -46C-142 -6 -94 22 -38 26C-4 26 14 6 0 -18Z',c)+l('M-186 -122C-142 -112 -100 -84 -70 -48M-186 -82C-148 -74 -116 -56 -90 -28',q,3.5);
const tail=(c=d,q=w)=>p('M-118 -146C-176 -118 -226 -78 -262 -30C-244 -16 -226 -14 -212 -20C-202 -10 -184 -8 -170 -16C-140 -44 -108 -64 -70 -78Z',c)+l('M-212 -20C-186 -54 -158 -80 -126 -98',q,3.5);
// THE key. One drawing: a shaft with two teeth, and a little house for a handle. (0,0) is its left end on the
// ground. The house always stands upright, so the key lies flat or is carried crosswise, never turned on end
const key=()=>p('M0 -47H232V-29H66V-8H48V-29H34V0H14V-29H0Z',y)+p('M230 0V-64L275 -104L320 -64V0Z',y)+p('M261 0V-34a14 14 0 0 1 28 0V0Z',w);
// the same key held in a beak: (0,0) is where the beak grips the shaft
const held=(z=.8,grip=100)=>size(z,()=>at(-grip,38,key(),0,'key'));
// Every app is a puzzle piece. jig cuts one: t r b l are 1 (a tab), -1 (a socket) or 0 (flat); R and N are the
// joint's round and neck, x and y where it sits along the edge. straight(draw) is a drawing with no joints: the apps
// carry no puzzle (the owner, 2026-12-24), only the website and the films do
let joints=true;const straight=draw=>{joints=false;try{return draw()}finally{joints=true}};
const jig=(W,H,{t=0,r=0,b:bo=0,l:le=0},{R=12,N=7,x=W/2,y=H/2}={})=>{if(!joints)t=r=bo=le=0;const a=(s,X,Y)=>`A${R} ${R} 0 1 ${s>0?1:0} ${X} ${Y}`;
 return'M0 0'+(t?`H${x-N}${a(t,x+N,0)}`:'')+`H${W}`+(r?`V${y-N}${a(r,W,y+N)}`:'')+`V${H}`+(bo?`H${x+N}${a(bo,x-N,H)}`:'')+'H0'+(le?`V${y+N}${a(le,0,y-N)}`:'')+'Z'};
// Every app has one symbol, drawn like everything else: an ink line, flat colours, white first and gold for the one
// thing that matters. (0,0) is its middle and it is about 72 wide. It goes on the app's tile and on its room
const E=4.6,round4=(x,yy,W,H,r)=>`M${x+r} ${yy}H${x+W-r}Q${x+W} ${yy} ${x+W} ${yy+r}V${yy+H-r}Q${x+W} ${yy+H} ${x+W-r} ${yy+H}H${x+r}Q${x} ${yy+H} ${x} ${yy+H-r}V${yy+r}Q${x} ${yy} ${x+r} ${yy}Z`;
const within=(a,c,inner)=>{const i='fl'+id++;return`<clipPath id="${i}"><path d="${a}"/></clipPath>${f(a,c)}<g clip-path="url(#${i})">${inner}</g>${p(a,'none',E)}`};
const SYMBOL={
 photo:()=>within(round4(-37,-31,74,62,10),m,o(16,-11,9,y,E)+p('M-48 40L-15 -9L6 20L17 7L48 40Z',b,E)),
 file:()=>p('M-36 24V-22Q-36 -30 -28 -30H-12L-3 -20H28Q36 -20 36 -12V24Z',y,E)+p('M-25 10V-12H25V10Z',w,E)+p(round4(-36,-3,72,34,8),y,E),
 cal:()=>within(round4(-33,-28,66,62,10),w,p('M-40 -40H40V-8H-40Z',k2,E))+p(round4(-20,-37,9,18,4),w,E)+p(round4(11,-37,9,18,4),w,E)+[[-17,5],[0,5],[17,5],[-17,21],[0,21]].map(a=>o(...a,4,k)).join('')+o(17,21,8,y,E),
 note:()=>p('M-31 -36H8L25 -19V36H-31Z',w,E)+p('M8 -36V-19H25Z',m,E)+l('M-19 -9H12M-19 5H4M-19 19H-6',k,E)+p('M4 30C2 8 14 -8 39 -13C43 8 31 25 9 28Z',lb,E)+l('M0 36C8 22 16 12 27 1',k,E),
 todo:()=>o(0,0,35,w,E)+l('M-16 1L-4 14L18 -13',k,16)+l('M-16 1L-4 14L18 -13',y,7),
 who:()=>p(round4(20,-24,18,17,4),y,E)+p(round4(20,-2,18,17,4),lb,E)+p(round4(-34,-36,62,72,9),w,E)+l('M-21 -36V36',k,E)+o(4,-10,10,b,E)+p('M-13 21A17 17 0 0 1 21 21Z',b,E),
 timer:()=>p(round4(-7,-41,14,14,3),w,E)+l('M27 -25L33 -31',k,E+3)+o(0,5,33,w,E)+p('M0 5V-18A23 23 0 0 1 19.900 16.500Z',y,E)+o(0,5,4,k),
 food:()=>p('M0 -14C-9 -23 -34 -21 -34 7C-34 27 -15 40 0 33C15 40 34 27 34 7C34 -21 9 -23 0 -14Z',w,E)+p('M1 -17C0 -32 11 -40 25 -40C26 -26 16 -16 1 -17Z','#2DBE8D',E)};
const symbol=(q,cx=0,cy=0,z=1,draw=SYMBOL[q])=>at(cx,cy,size(z,draw));
// the app's logo: its symbol on a tile of its colour
const icon=(q,c=APP[q],draw)=>`<rect x="2.300" y="2.300" width="115.400" height="115.400" rx="28" fill="${c}" stroke="${k}" stroke-width="${E}"/>`+symbol(q,60,60,1,draw);
// an app on its way to the house: a loose piece, in a beak, on a shelf, in a folder
const card=(q,W=64,H=74)=>p(jig(W,H,{t:1,r:1,l:-1},{R:8,N:5}),APP[q])+symbol(q,W/2+8,H/2+1,.52*Math.min(W/64,H/74));

/* Owen */
const tuft='M20 -360C8 -386 -10 -400 -36 -406C-32 -390 -26 -380 -18 -372C-32 -374 -44 -370 -54 -362C-36 -358 -20 -350 -8 -340Z';
const owen=({eye:e='open',wings:q='down',open=0,leg=1}={})=>(q==='cheer'?at(-6,-214,up(),22,'wing',.92):'')+at(0,0,tail(),0,'tail')+(leg?legs([-16,46]):'')+p(tuft,b)+body(SIL,b,p(FRONT,w,4))+beak(open)+eye(94,-262,e)+(q==='down'?at(0,0,side(),0,'wing'):at(-14,-168,up(),q==='hello'?8:-20,'wing',.94));
const sit=a=>at(-72,0,key())+at(0,-46,owen(a));
const /* white in an ink line: it reads on any paint, by day and night */said=(a,n)=>l(a,k,n+9)+l(a,w,n),zz=at(196,-350,said('M0 0H26L0 30H26M40 -46H76L40 -6H76',7)),ask=at(238,-330,said('M-22 -26C-22 -58 26 -58 26 -26C26 -4 2 -6 2 18M2 44h.1',9));
const poses={stand:sit,hello:()=>owen({wings:'hello',eye:'happy',open:1}),think:()=>owen({eye:'up'})+ask,cheer:()=>owen({wings:'cheer',eye:'happy',open:1}),sleep:()=>owen({eye:'shut'})+zz};
const fly=({hold=1,c=b,wc=d,load=''}={})=>at(-10,150,at(4,-214,up(wc),30,'wing',1.08)+at(0,0,tail(wc),0,'tail')+p(tuft,b)+body(SIL,c,p(FRONT,w,4))+(load?at(206,-246,load,-12,'prop'):hold?at(200,-253,held(.84,82),-12):'')+beak()+eye(94,-262)+at(-6,-160,up(wc),-8,'wing',1.2),12);

/* Bill, the pelican: a huge beak with a pouch full of your things */
const bill=()=>at(4,-2,tail(),0,'tail',.96)+legs([-22,42])
 +f('M112 -300C176 -330 262 -392 336 -452C354 -462 364 -446 354 -430C300 -352 210 -290 118 -262Z')+l('M146 -296C208 -328 266 -371 314 -415',w,3)
 +at(170,-322,card('note',54,66),-12,'prop cargo')+at(216,-356,card('photo'),2,'prop cargo')+at(278,-340,card('cal'),14,'prop cargo')+at(176,-292,card('file',60,60),-4,'prop cargo')
 +p('M112 -276C190 -252 280 -254 366 -282C366 -186 300 -126 226 -138C156 -148 108 -204 112 -276Z',b)+l('M150 -218C172 -186 200 -170 232 -168M188 -226C214 -204 248 -200 278 -208',w,3.5)
 +body('M56 -378C106 -378 136 -342 136 -300C136 -258 112 -238 124 -204C138 -180 162 -164 162 -124C162 -62 94 -28 4 -28C-88 -28 -160 -72 -168 -128C-146 -178 -66 -176 -36 -228C-20 -254 -24 -300 -16 -324C-4 -358 22 -378 56 -378Z',w)
 +eye(88,-296)+at(-8,18,side(),0,'wing',.94)
 +p('M-24 -326C-60 -334 -92 -322 -108 -302C-80 -294 -48 -298 -20 -304Z',d)+p('M-22 -318C-24 -380 14 -408 58 -408C104 -408 136 -378 138 -334C90 -350 26 -346 -22 -318Z',k)+p('M-22 -322C26 -350 90 -354 138 -338L138 -318C90 -332 28 -328 -20 -300Z',b);

/* Tap, the woodpecker: a long chisel beak, a crest, the hammer on his belt */
const hammer=()=>p('M-8 -8H8V96H-8Z')+p('M-36 -40H26L46 -20L26 2H-36Z',g);
const tap=()=>at(0,0,tail(k2),0,'tail')+legs([-16,46])
 +p('M84 -350C62 -400 20 -436 -40 -446C-34 -424 -26 -410 -16 -398C-44 -404 -74 -398 -98 -380C-76 -368 -60 -358 -48 -346C-68 -340 -84 -326 -92 -308C-66 -304 -44 -300 -30 -292Z',b)
 +body(SIL,k,p(FRONT,w,4)+f('M-190 -118C-60 -84 80 -84 190 -122V-84C80 -46 -60 -46 -190 -80Z',b)+l('M-190 -118C-60 -84 80 -84 190 -122M-190 -80C-60 -46 80 -46 190 -84',k,5)+p('M64 -106H100V-56H64Z',w))
 +f('M134 -294C190 -292 262 -274 316 -254C262 -250 190 -240 136 -234Z')+l('M150 -262C196 -260 240 -257 276 -254',w,3)
 +eye(94,-262)+at(0,0,side(k2,w,l('M-92 -164C-60 -152 -20 -148 32 -152M-62 -184C-34 -176 -4 -174 34 -178',w,6)),0,'wing')
 +at(138,-86,size(.8,hammer),-8,'prop');

/* Luna, the owl: owls do look straight at you; a small hooked beak, the lantern on her scarf */
const lantern=()=>l('M-15 6C-15 -20 15 -20 15 6',k,5)+p('M-24 6H24L32 24H-32Z',k)+p('M-26 24H26V88H-26Z',y)+f('M0 36C14 54 13 74 0 76C-13 74 -14 54 0 36Z',w)+p('M-34 88H34V100H-34Z',k);
const fold=(c=d,q=w)=>p('M4 0C-42 14 -74 74 -62 168C-44 166 -32 158 -25 147C-10 149 4 141 11 128C25 126 36 114 39 98C52 56 40 12 4 0Z',c)+l('M-25 147C-14 126 -8 108 -6 86M11 128C18 112 21 96 20 78',q,3.5);
const luna=()=>legs([-38,38])+p('M-128 -240C-136 -286 -146 -324 -152 -360C-118 -354 -86 -342 -62 -326H62C86 -342 118 -354 152 -360C146 -324 136 -286 128 -240Z',k)
 +body(egg(154,312),k,`<ellipse cx="0" cy="-58" rx="106" ry="98" fill="${w}"/>`+ticks([[-66,-98],[66,-98],[-60,-68],[60,-68],[-32,-44],[32,-44]]))
 +f('M0 -208C-14 -290 -122 -300 -122 -226C-122 -164 -46 -146 0 -164C46 -146 122 -164 122 -226C122 -300 14 -290 0 -208Z',w)
 +[-1,1].map(s=>`<g class="eye">${o(s*56,-230,33,b)}${o(s*56,-230,22,k)}${o(s*56+8,-239,7)}</g>`).join('')
 +p('M-15 -216C-8 -226 8 -226 15 -216C19 -196 13 -174 0 -160C-13 -174 -19 -196 -15 -216Z',g,4.5)
 +p('M-152 -148C-70 -118 70 -118 152 -148L154 -118C70 -88 -70 -88 -154 -118Z',b)
 +at(0,-112,size(.84,lantern),0,'prop')+at(-126,-190,fold(k2),0,'wing',.92)+at(126,-190,fold(k2),0,'wing',.92,-.92);

/* Mabel and the chicks */
const petal=(c,L)=>p(`M0 0C-30 ${-L*.3} -34 ${-L*.8} 0 ${-L}C34 ${-L*.8} 30 ${-L*.3} 0 0Z`,c)+l(`M0 ${-L*.25}V${-L*.7}`,w,3.5);
const chick=(x,z,q='open')=>at(x,0,size(z,()=>at(0,0,tail(lb,k),0,'tail')+legs([-16,46])+p(tuft,b)+body(SIL,lb,p(FRONT,w,4))+at(198,-253,held(1.1,68))+beak()+eye(94,-262,q,20)+at(0,0,side(b),0,'wing')));
const HEN='M74 -334C116 -334 138 -304 137 -270C137 -236 176 -206 176 -142C176 -70 106 -30 10 -30C-86 -30 -156 -78 -162 -152C-164 -180 -152 -196 -140 -200C-100 -176 -30 -180 6 -226C30 -256 24 -334 74 -334Z';
const mabel=()=>at(-124,-150,at(0,0,petal(d,130),-78)+at(0,0,petal(d,136),-16)+at(0,0,petal(b,152),-47),0,'tail')+legs([-22,44])
 +p('M34 -318C8 -334 20 -368 46 -360C44 -390 86 -394 92 -364C114 -376 136 -350 116 -322Z',b)
 +body(HEN,w,p('M-200 -122C-60 -96 60 -104 200 -150V10H-200Z',b))
 +p('M130 -254C146 -246 150 -218 134 -210C118 -214 116 -240 130 -254Z',b,4)+f('M122 -300C152 -300 176 -286 190 -266C168 -254 144 -250 124 -254Z')+l('M134 -276C150 -274 162 -271 172 -267',w,3)
 +eye(88,-282)+at(34,-76,size(.44,key),-7,'key')+p('M46 -80C84 -82 122 -88 160 -98V-72Q158 -50 138 -46L70 -40Q48 -40 46 -58Z',b,4)
 +at(-2,14,side(lb,k),0,'wing',.86);
const nest=()=>mabel()+chick(272,.4)+chick(-332,.32,'happy');

/* Magnus, the magpie: a heavy hooked beak, and the bill he hands you */
const rent=p('M-48 0H48V128L32 118L16 128L0 118L-16 128L-32 118L-48 128Z')+T('RENT',0,44,31)+l('M-30 64H30M-30 84H14',k,4);
const magnus=({paper=at(0,0,rent,3)}={})=>at(0,0,p('M-112 -150C-190 -128 -262 -92 -326 -44C-334 -30 -324 -16 -308 -18C-296 -20 -286 -26 -276 -32C-282 -16 -270 -2 -254 -8C-196 -42 -130 -66 -62 -76Z',k2)+l('M-276 -32C-232 -62 -180 -88 -130 -104',w,3.5),0,'tail')+legs([-16,46])
 +body(SIL,k,p('M210 -210C130 -218 60 -176 20 -110C0 -60 20 0 60 10H210Z',w,4)+ticks([[86,-120],[124,-140],[110,-88],[146,-104],[80,-72]]))
 +at(218,-240,paper,0,'paper')
 +p('M130 -296C186 -304 236 -276 244 -222C230 -238 212 -244 196 -244C176 -238 152 -234 134 -234Z',g)+l('M146 -262C166 -260 182 -256 198 -246',k,3.5)
 +o(88,-266,25)+o(95,-259,13,k)+o(100,-264,4)+f('M58 -296H118V-270H58Z')+l('M63 -269H113',g,4)+o(88,-266,32,'none',5,g)+l('M62 -246C44 -226 44 -204 54 -186',g,3)
 +at(42,-348,p('M-66 -104L66 -104L58 0L-58 0Z',g)+f('M-61 -34L61 -34L58 0L-58 0Z')+p('M-98 -2C-50 -18 50 -18 98 -2C70 22 -70 22 -98 -2Z',g),-9,'prop')
 +at(0,0,side(k2,w),0,'wing');
const box=()=>p('M-78 -92H78V0H-78Z',g)+p('M-86 -114H86V-86H-86Z',g)+l('M-10 -92v-14a10 10 0 0 1 20 0v14',k,6)+p('M-19 -92H19V-56H-19Z',k)+at(-64,-68,p('M0 0H36V42H0Z')+f('M5 34L14 17L20 25L24 21L31 34Z'))+at(28,-68,p('M0 0H36V42H0Z')+f('M7 12H16L19 16H29V31H7Z'));

/* the place */
const cloud=(x,yy,s=1,c=w)=>at(x,yy,size(s,()=>p('M-96 30C-128 28 -128 -14 -94 -16C-92 -48 -50 -56 -34 -34C-16 -70 40 -64 44 -28C70 -44 100 -26 92 0C122 0 122 30 94 30Z',c)+l('M-52 2C-46 -8 -34 -10 -26 -4M20 -8C30 -18 44 -14 48 -4')),0,'cloud');
// THE house: a puzzle. Four pieces by two, 100 x 125 each, under a roof whose sockets hold them; the roof carries
// the key. One slot, bottom right, stays open for the app a home adds.
const CW=100,CH=125,ROOMS=[['photo',0,0],['file',1,0],['cal',2,0],['note',3,0],['todo',0,1],['who',2,1]];
const spot=(c,r)=>[c*CW-200,r*CH-250],joint={R:12,N:7,x:50,y:32};
const tile=(c,r,fill,e={})=>p(jig(CW,CH,{t:r?-1:1,r:c<3?1:0,b:r?0:1,l:c?-1:0,...e},joint),fill);
const room=(q,c,r)=>tile(c,r,APP[q])+symbol(q,50,72,.72);
const placed=(q,c,r,cls='win')=>{const[x,yy]=spot(c,r);return at(x+50,yy+62,at(-50,-62,room(q,c,r)),0,cls)};
const slot=()=>at(...spot(3,1),`<path d="${jig(CW,CH,{t:-1,l:-1},joint)}" fill="none" stroke="${k}" stroke-width="${5*Z}" stroke-linecap="round" stroke-dasharray="1 ${12*Z}"/>`);
// lit: false leaves the pieces blank, for the pages and videos that click them in one by one; app fills the open
// slot. The smoke waits behind the chimney until something moves it
const house=({lit=true,app}={})=>[0,1,2].map(i=>at(129,-394,o(0,0,10+i*2,w,4),0,'smoke s'+i)).join('')+p('M108 -330V-402H150V-298Z')+f('M102 -412H156V-396H102Z')
 +slot()+ROOMS.map(([,c,r])=>at(...spot(c,r),tile(c,r,m))).join('')+at(...spot(1,1),tile(1,1,w))+at(-50,0,size(.8,()=>f('M-40 0V-78A40 40 0 0 1 40 -78V0Z')+at(-40,0,p('M0 0V-78A40 40 0 0 1 80 -78V0Z',y)+o(62,-44,5,k),0,'door')))
 +(lit?ROOMS.map(a=>placed(...a)).join(''):'')+(app?placed(app,3,1,'win own'):'')
 +p('M-232 -250L0 -434L232 -250'+(joints?[150,50,-50,-150]:[]).map(x=>`H${x+7}A12 12 0 1 0 ${x-7} -250`).join('')+'Z',b)+at(-72,-284,size(.45,()=>key()));
return{SIL,FRONT,body,petal,up,tuft,legs,jig,straight,SYMBOL,symbol,icon,within,round4,ROOMS,spot,tile,room,owen,sit,poses,fly,bill,tap,luna,chick,mabel,nest,magnus,box,cloud,house,key,held,size,side,tail,card,p,f,l,o,at,T,eye,beak,k,w,b,d,lb,m,y,g,k2,APP};
})();
