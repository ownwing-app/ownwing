// The motion of ownwing.app's home. Scenes arrive finished; this decides where they start.
// With reduced motion nothing below the first block runs and every scene stays finished.
import gsap from 'gsap';
import {ScrollTrigger} from 'gsap/ScrollTrigger';
import Paint from './paint.js';
import Scenes from './scenes.js';
{
const $=(s,r=document)=>r.querySelector(s),$$=(s,r=document)=>[...r.querySelectorAll(s)];
const phone=matchMedia('(max-width:900px)'),still=matchMedia('(prefers-reduced-motion:reduce)');
const G=gsap,moves=!still.matches;
document.documentElement.classList.add('live');if(moves){G.registerPlugin(ScrollTrigger);document.documentElement.classList.add('moves')}
const BLUE='#3667F6',PALE='#A9C4FF',GOLD='#FFC83D',{ease:land,D:LAND}=Paint.spring(),{clamp}=Paint;
still.addEventListener('change',()=>location.reload());

/* pictures */
const FILES=[['p01','IMG_0412.jpg','3.1 MB'],['p02','IMG_0415.jpg','2.8 MB'],['p03','IMG_0419.heic','1.9 MB'],['p04','IMG_0420.jpg','3.4 MB'],['p05','IMG_0433.jpg','2.2 MB'],['p06','IMG_0434.mov','48 MB'],['p07','IMG_0441.jpg','3.0 MB'],['p08','IMG_0452.heic','2.1 MB'],['p09','IMG_0458.jpg','2.7 MB'],['p10','IMG_0460.jpg','3.3 MB'],['p11','IMG_0467.heic','1.8 MB'],['p12','IMG_0471.jpg','2.9 MB']];
const sheet='<svg viewBox="0 0 48 58" aria-hidden="true"><path d="M4 4H31L44 17V54H4Z M31 4V17H44" fill="#fff" stroke="#14183D" stroke-width="5" stroke-linejoin="round"/></svg>';
$('#wall').innerHTML=`<ul>${FILES.map(f=>`<li><img src="/photos/${f[0]}.webp" alt="" width="320" height="320"></li>`).join('')}</ul><ul class="files">${FILES.map(f=>`<li>${sheet}<span>${f[1]}</span><small>${f[2]}</small></li>`).join('')}</ul>`;
$('#wall').insertAdjacentHTML('beforeend','<p class="path"><code>/users/alice/Photos/2026/03 Lisbon/</code></p>');
$$('[data-room]').forEach(e=>e.innerHTML=Scenes.rooms[e.dataset.room]());
$('#s-make').innerHTML=Scenes.tap();$('#s-night').innerHTML=Scenes.night();$('#s-family').innerHTML=Scenes.family();$('#s-rent').innerHTML=Scenes.rent();

/* the paint: one flat colour per section, with a straight edge */
const scene=n=>$(`[data-scene=${n}]`),hostOf=n=>$('.stick',scene(n))||scene(n),paint={};
for(const[n,c]of[['hero',BLUE],['rent','#C8CDDC'],['moving',BLUE],['plumbing',PALE],['rooms',BLUE],['make','#FF9A3D'],['street',PALE],['night',GOLD],['start',BLUE]])paint[n]=Paint.on(hostOf(n),c);
$$('.night [data-cut]').forEach(paint.night.cut);
// from a scene's own units to pixels of its section
const place=(n,x,y)=>{const m=$('#s-'+n+' svg').getScreenCTM(),r=hostOf(n).getBoundingClientRect();return{x:x*m.a+m.e-r.left,y:y*m.d+m.f-r.top,k:m.a}};
const ground=n=>place(n,0,Scenes.GROUND[n](phone.matches)).y;
// words that change letter by letter, each tipping up from below
const say=(box,t)=>{if(box.dataset.t===t)return;box.dataset.t=t;$$('b',box).forEach(b=>{b.innerHTML=[...t].map((c,i)=>`<i style="--i:${i}">${{' ':'&nbsp;','<':'&lt;','&':'&amp;'}[c]??c}</i>`).join('')});box.classList.add('tip')};
// a number rolls only the digits that changed
const roll=(sel,n)=>$$(sel).forEach(e=>{const was=e.dataset.n??e.textContent,now=String(n);if(was===now&&e.dataset.n)return;e.dataset.n=now;e.innerHTML=[...now].map((c,i)=>`<span${was.length===now.length&&was[i]===c?'':' class="roll"'}>${c}</span>`).join('')});
const NAME={photo:'Photos',file:'Files',cal:'Calendar',note:'Notes',todo:'Reminders',who:'Contacts'};

/* the bar: a drop of the section's colour sits on the place you are in */
const drop=(box,el,c)=>{const d=$('.blob',box);if(!el)return d.style.setProperty('--s',0);d.style.setProperty('--x',el.offsetLeft+'px');d.style.setProperty('--w',el.offsetWidth+'px');d.style.setProperty('--s',1);if(c)d.style.setProperty('--c',c)};
const mid=new IntersectionObserver(es=>es.forEach(e=>{if(!e.isIntersecting)return;const n=e.target.dataset.scene;$$('#places a').forEach(a=>a.classList.toggle('here',a.dataset.place===n));drop($('#places'),$(`#places [data-place=${n}]`),n==='street'?PALE:GOLD)}),{rootMargin:'-50% 0px -50% 0px'});$$('section').forEach(s=>mid.observe(s));

/* what is on screen */
const seen=new IntersectionObserver(es=>es.forEach(e=>e.target.classList.toggle('on',e.isIntersecting)),{rootMargin:'0px'});$$('section').forEach(s=>seen.observe(s));

/* 6: Tap builds the app you type */
const tower=$('#tower'),TINT=['#FF9A3D','#A9C4FF','#EE5596'];let floors=0,built=0,job;
const build=name=>{
  job?.progress(1);if(floors===3){tower.innerHTML='';floors=0}const tint=TINT[built++%3],big=$('.make .giant');
  $('.over',tower)?.remove();tower.insertAdjacentHTML('beforeend',`<g>${Scenes.added(floors,tint)}</g><g class="over">${Scenes.roof(floors)}</g>`);
  const g=$$('.fresh',tower).pop(),lid=$('.lid',tower);$('.ini',g).textContent=name[0].toUpperCase();$('.nm',g).textContent=name;$('.nm',g).setAttribute('font-size',Math.min(19,165/name.length));floors++;
  $('#slug').textContent=name.toLowerCase().trim().replace(/[^\p{L}\p{N}]+/gu,'-').replace(/^-|-$/g,'')||'my-app';
  const show=()=>{paint.make.color(tint);say(big,name);big.style.fontSize=Math.min(innerWidth*(phone.matches?.2:.13),big.offsetWidth/(name.length*.56))+'px'};
  const near=floors===1?-142:0;if(!moves){show();return $('.tapper').setAttribute('transform',`translate(${near} 0)`)}
  const li=$$('.log li');
  job=G.timeline().to('.tapper',{x:near,duration:.45,ease:'power3.inOut'},0).fromTo('.pecker',{rotation:0,svgOrigin:'0 0'},{rotation:9,duration:.09,repeat:9,yoyo:true,ease:'power1.inOut'},0)
   .fromTo('.chips path',{opacity:1,x:0,y:0},{opacity:0,x:i=>[-26,-40,-8][i],y:i=>[-40,-6,-60][i],duration:.32,repeat:2,ease:'power2.out'},.1).set('.chips path',{opacity:0})
   .fromTo(g,{x:130,y:-110,rotation:26,opacity:0,svgOrigin:'0 0'},{x:0,y:0,rotation:0,opacity:1,duration:.75,ease:'power3.inOut'},.45).call(()=>{show();navigator.vibrate?.(12)},null,1.18).fromTo(g,{scale:1},{scale:1.07,duration:.09,repeat:1,yoyo:true,immediateRender:false},1.18)
   .fromTo(li,{opacity:.25,x:-8},{opacity:1,x:0,duration:.35,stagger:.28,ease:'power3.out'},.5);
  if(lid)job.fromTo(lid,{y:-120,opacity:0},{y:0,opacity:1,duration:LAND,ease:land},1.15);
};
if(moves)G.set('.chips path',{opacity:0});else $('.chips')?.remove();
$('#make').addEventListener('submit',e=>{e.preventDefault();const i=$('#idea'),v=i.value.trim();build(v||'Chores');i.value=''});
$$('.ideas button').forEach(b=>b.addEventListener('click',()=>build(b.textContent)));

/* 5: the house is a puzzle. Each piece is cut to the size its words need, so it fits at any width */
const home=$('.home'),all=$$('.piece');let list=all;$('.perch').innerHTML=Scenes.perch();
const cutout=()=>{
  const at=e=>+getComputedStyle(e).order;list=[...all].sort((a,b)=>at(a)-at(b));
  const n=+getComputedStyle(home).getPropertyValue('--n'),small=home.clientWidth<480,R=small?13:19,N=R*.58,W=Math.round(home.clientWidth);
  const top=$('.top');top.innerHTML=Scenes.gable(W,top.clientHeight,n,small?16:42,R);home.classList.add('made');
  list.forEach((e,i)=>{const q=$('.p',e),w=q.offsetWidth,h=q.offsetHeight,row=i/n|0,col=i%n,slot=e.classList.contains('slot'),rows=list.length/n;
    const edges={t:row?-1:1,r:col<n-1?1:0,b:row<rows-1?1:0,l:col?-1:0};
    $$('.cut,.way',q).forEach(x=>x.remove());q.insertAdjacentHTML('afterbegin',Scenes.piece(w,h,edges,{R,N,y:small?52:70},slot?'none':getComputedStyle(e).getPropertyValue('--c').trim(),slot));
    if(e.classList.contains('door'))q.insertAdjacentHTML('beforeend',Scenes.doorway(w,h).replace('<svg','<svg class="way"'))});
};
const named=$('.named');named.innerHTML='<b></b>';
// the ground under the house takes the colour and the name of a piece, or OwnWing's own
const call=e=>{const k=e&&Object.keys(NAME).find(n=>e.classList.contains(n));paint.rooms.color(k?getComputedStyle(e).getPropertyValue('--c').trim():BLUE);named.style.setProperty('--on',k?'var(--ink)':'#fff');say(named,k?NAME[k]:'Home')};
let clicked=!moves;all.forEach(e=>{if(!Object.keys(NAME).some(n=>e.classList.contains(n)))return;e.addEventListener('pointerenter',v=>v.pointerType==='mouse'&&clicked&&call(e));e.addEventListener('pointerleave',v=>v.pointerType==='mouse'&&clicked&&call(null));e.addEventListener('click',v=>v.pointerType!=='mouse'&&clicked&&call(e))});
cutout();let wide=innerWidth;addEventListener('resize',()=>{if(innerWidth!==wide){wide=innerWidth;cutout();level()}});document.fonts?.ready.then(()=>{cutout();level()});
// with a mouse, a piece can be picked up; it clicks back when you let go
if(moves)all.filter(e=>!e.classList.contains('slot')).forEach(e=>{const q=$('.p',e);let s;
  e.addEventListener('pointerdown',v=>{if(v.pointerType!=='mouse'||v.button)return;s=[v.clientX,v.clientY];e.setPointerCapture(v.pointerId);e.classList.add('held');G.to(q,{rotation:-3,scale:1.03,duration:.2,ease:'power3.out',overwrite:'auto'})});
  e.addEventListener('pointermove',v=>s&&G.set(q,{x:v.clientX-s[0],y:v.clientY-s[1]}));
  for(const n of['pointerup','pointercancel'])e.addEventListener(n,()=>{if(!s)return;s=null;G.to(q,{x:0,y:0,rotation:0,scale:1,duration:LAND,ease:land,overwrite:true,onComplete:()=>e.classList.remove('held')})})});

/* 8: the light. The gold is the lantern's; its edge is the control, and the photos under it show their files */
const wall=$('#wall'),pull=$('.pull'),files=$('.files'),glow={f:.5};paint.night.cuts.push({el:files,u:files});
const lightY=f=>{const r=wall.getBoundingClientRect(),h=files.getBoundingClientRect().height,t=r.top-scene('night').getBoundingClientRect().top;return t+h+34-(h+74)*f};
const light=(f,snap)=>{glow.f=clamp(f,0,1);const n=Math.round(glow.f*12);paint.night.to(lightY(glow.f),snap||!!drag);if(+pull.getAttribute('aria-valuenow')!==n||!pull.dataset.on){pull.dataset.on=1;pull.setAttribute('aria-valuenow',n);pull.setAttribute('aria-valuetext',`${n} of 12 shown as files`);roll('.count',n);if(drag)navigator.vibrate?.(8)}
  const look=glow.f<.04?0:glow.f>.96?2:Math.abs(glow.f-.5)<.06?1:-1;$$('.seg button').forEach(b=>b.setAttribute('aria-pressed',+b.dataset.look===look));drop($('.seg'),$(`.seg [data-look="${look}"]`))};
let drag=null,touched=false;const grip=()=>{const r=wall.getBoundingClientRect(),h=scene('night').getBoundingClientRect();return r.left-h.left+r.width/2};
paint.night.after=()=>{const x=paint.night.grip??=grip();pull.style.transform=`translate(${(x-32).toFixed(1)}px,${(paint.night.level-26).toFixed(1)}px)`};
$$('.seg button').forEach(b=>b.addEventListener('click',()=>{touched=true;light([0,.5,1][+b.dataset.look])}));
for(const el of[pull,wall]){el.addEventListener('pointerdown',e=>{if(el===wall&&e.pointerType!=='mouse')return;drag={y:e.clientY,f:glow.f,moved:0};touched=true;el.setPointerCapture(e.pointerId);if(el===wall)e.preventDefault()});
  el.addEventListener('pointermove',e=>{if(!drag)return;const h=files.getBoundingClientRect().height+74;drag.moved=Math.max(drag.moved,Math.abs(e.clientY-drag.y));light(drag.f+(drag.y-e.clientY)/h)});
  for(const n of['pointerup','pointercancel'])el.addEventListener(n,()=>{drag=null})}
wall.addEventListener('click',e=>{if(e.pointerType==='mouse')return;touched=true;light((lightY(0)-(e.clientY-scene('night').getBoundingClientRect().top))/(lightY(0)-lightY(1)))});
pull.addEventListener('keydown',e=>{const d={ArrowUp:1,ArrowRight:1,ArrowDown:-1,ArrowLeft:-1,PageUp:4,PageDown:-4,Home:-12,End:12}[e.key];if(!d)return;e.preventDefault();touched=true;light((Math.round(glow.f*12)+d)/12)});

/* the scenes that depend on the screen's shape, and everything GSAP drives */
let ctx,flown=false;
// where every edge belongs, worked out again when the page changes shape
const level=()=>{const art=$('#s-hero');art.style.transform='';if(!phone.matches){const h=$('h1'),r=h.getBoundingClientRect(),want=r.bottom-hostOf('hero').getBoundingClientRect().top+parseFloat(getComputedStyle(h).fontSize)*.16;const g0=ground('hero'),top=hostOf('hero').getBoundingClientRect().top,dock=$('.dock').getBoundingClientRect(),owl=$('#s-hero .luna').getBoundingClientRect();
  // on a small screen the house gets smaller, so that Luna stays clear of the bar
  const z=owl.left<dock.right+20?clamp((want-dock.height-28)/(g0-(owl.top-top)),.6,1):1;art.style.transformOrigin=`100% ${g0.toFixed(1)}px`;art.style.transform=`translateY(${(want-g0).toFixed(1)}px) scale(${z.toFixed(3)})`}paint.night.grip=null;
  for(const n of['hero','rent','moving','plumbing','make','street','start'])paint[n].to(ground(n),true);
  paint.rooms.to(home.getBoundingClientRect().bottom-scene('rooms').getBoundingClientRect().top-12,true);Paint.measure();light(glow.f,true)};
const draw=()=>{
  ctx?.revert();const ph=phone.matches;
  for(const n of['hero','moving','plumbing','street'])$('#s-'+n).innerHTML=Scenes[n](ph);$('#s-start').innerHTML=Scenes.gathered(ph);
  $('#s-hero svg').setAttribute('preserveAspectRatio','xMaxYMax meet');$('#s-moving svg').setAttribute('preserveAspectRatio','xMidYMax meet');
  if(!moves){$('.arriving').remove();$$('#s-moving .cargo').forEach(e=>e.setAttribute('opacity',0));level();if(!built)build('Chores');call(null);return}
  level();
  ctx=G.context(()=>{
    G.set('.win,svg .door,.load,.brick,.early,.late,.bar,.lands,.unroll,.paper,.key',{svgOrigin:'0 0'});
    const once=(trigger,start='top 62%')=>({trigger,start,toggleActions:'play none none reset'}),scrub=(trigger,start='top top',end='bottom bottom')=>({trigger,start,end,scrub:.6});

    /* 1: Owen brings the key, and the house lights up */
    const h=G.timeline(ph?{scrollTrigger:{trigger:'#s-hero',start:'45% bottom',once:true}}:{});if(flown)G.set('.arriving',{display:'none'});else{
    G.set('.perched',{opacity:0});h.fromTo('.arriving',{x:ph?-760:260},{x:0,duration:1.9,ease:'sine.inOut'},.5).fromTo('.arriving',{y:ph?-120:-900,rotation:ph?-6:10},{y:0,rotation:0,duration:1.9,ease:'power2.in'},.5)
     .set('.arriving',{display:'none'},2.4).set('.perched',{opacity:1},2.4)
     .fromTo('#s-hero .door',{scaleX:1},{scaleX:.32,duration:.7,ease:'power3.inOut'},2.7).fromTo('#s-hero .win',{opacity:0,scale:.6},{opacity:1,scale:1,duration:LAND,stagger:.13,ease:land},2.85).add(()=>flown=true);
    }
    G.fromTo('.hero .copy>*,.hero .row>*',{y:64},{y:0,duration:LAND,ease:land,stagger:.045,delay:1});

    /* 2 */
    G.fromTo('.unroll',{y:-560},{y:0,ease:'none',scrollTrigger:scrub('.rent','top 70%','bottom 75%')});
    G.timeline({scrollTrigger:once('.rent'),repeat:-1,repeatDelay:1.6}).fromTo('.rattle',{x:0},{x:5,duration:.06,repeat:9,yoyo:true,stagger:.12,ease:'none'});
    G.fromTo('#s-rent .paper',{rotation:-4},{rotation:4,duration:1.6,repeat:-1,yoyo:true,ease:'sine.inOut',scrollTrigger:{trigger:'.rent',toggleActions:'play pause resume pause'}});

    /* 3 */
    let landed=0;const word=$('.moving .giant'),F6=['photo','file','cal','note','todo','who'],count=()=>{const n=F6.filter((_,i)=>m.time()>=1.98+i*.62).length;if(n!==landed)say(word,n?NAME[F6[(landed=n)-1]]:(landed=0,''))};
    const m=G.timeline({scrollTrigger:scrub('.moving'),onUpdate:count});m.fromTo('.bill',{x:ph?-420:-760},{x:0,duration:1,ease:'power2.out'},0);
    $$('.load').forEach((e,i)=>{const t=1+i*.62;m.fromTo(e,{x:+e.dataset.x},{x:0,duration:1,ease:'none'},t).fromTo(e,{y:+e.dataset.y},{keyframes:[{y:Math.min(+e.dataset.y,0)-(ph?90:190),ease:'power2.out',duration:.5},{y:0,ease:'power2.in',duration:.5}]},t)
      .fromTo(e,{rotation:-40,scale:.55},{rotation:0,scale:1,duration:1,ease:'power1.inOut'},t).fromTo(e,{opacity:0},{opacity:1,duration:.06},t)});
    $$('.cargo').forEach((e,i)=>m.fromTo(e,{opacity:1},{opacity:0,duration:.06},1.05+[3,0,2,1][i]*.62));m.fromTo('.cheer',{x:ph?200:760},{x:0,duration:.7,ease:'power2.out'},4.8).to({},{duration:.7});

    /* 4 */
    const q=G.timeline({scrollTrigger:scrub('.plumbing')}),D=(e,k)=>+e.dataset[k];q.to({},{duration:.35});
    q.fromTo('.brick',{x:(i,e)=>D(e,'x'),y:(i,e)=>D(e,'y'),rotation:(i,e)=>D(e,'r')},{x:0,y:0,rotation:0,duration:1.3,ease:'power2.inOut',stagger:.025},.35)
     .fromTo('.early',{x:(i,e)=>D(e,'x'),y:(i,e)=>D(e,'y')},{x:0,y:0,duration:1.2,ease:'power2.inOut'},.7).fromTo('.bar',{y:70},{y:0,duration:.5,ease:'power2.out'},1.7).fromTo('.bar',{opacity:0},{opacity:1,duration:.05},1.7)
     .to('.swap span:first-child',{opacity:0,y:-14,duration:.3},1.5).fromTo('.swap span:last-child',{opacity:0,y:14},{opacity:1,y:0,duration:.35},1.75)
     .fromTo('.late',{y:-260,opacity:0},{y:0,opacity:1,duration:LAND,stagger:.14,ease:land},2.1).fromTo('.owenland',{x:-900,y:-200},{x:0,y:0,duration:.8,ease:'power2.out'},2.3).to({},{duration:.5});

    /* 5: the pieces lie about, then click together from the ground up; the roof goes on and Owen lands on it */
    const one=+getComputedStyle(home).getPropertyValue('--n')===2,z=ph?.34:one?.6:1,rows=list.length/(one?2:4);
    const LIE=[[-150,-70,-16],[70,-110,11],[-60,-90,-9],[170,-40,18],[-190,120,14],[60,170,-12],[-40,130,17]];
    const j=G.timeline({scrollTrigger:once('.home',ph?'top 45%':'top 58%')});let t=0;clicked=false;say(named,'Home');
    for(let r=rows-1;r>=0;r--)list.forEach((e,i)=>{if((i/(one?2:4)|0)!==r||e.classList.contains('slot'))return;const[x,y,a]=LIE[i%7];
      j.fromTo(e,{x:x*z,y:y*z,rotation:a},{x:0,y:0,rotation:0,duration:.62,ease:'power3.inOut'},t).fromTo($('.p',e),{scale:1},{scale:1.035,duration:.09,repeat:1,yoyo:true,ease:'power1.out',immediateRender:false},t+.6).call(()=>call(e),null,t+.6);t+=.2});
    j.fromTo('.top',{y:-95*z,rotation:-5},{y:0,rotation:0,duration:LAND,ease:land},t+.3).call(()=>{call(null);clicked=true},null,t+.55)
     .fromTo('.perch',{x:-420*z,y:-190*z,opacity:0},{x:0,y:0,opacity:1,duration:.8,ease:'power3.out'},t+.85)
     .fromTo('.home .door .door',{scaleX:1},{scaleX:.32,duration:.6,ease:'power3.inOut'},t+1.1)
     .fromTo('.slot',{scale:1},{scale:1.05,duration:.45,repeat:3,yoyo:true,ease:'sine.inOut'},t+1.5);

    /* 6 */
    ScrollTrigger.create({trigger:'.make',start:'top 45%',once:true,onEnter:()=>floors||build('Chores')});

    /* 7 */
    const B0=ph?430:600,W=ph?960:1860,N=ph?3:5,st=ph?270:330,x0=ph?110:130,w=$$('#s-street .own');G.set(w,{opacity:0});
    const p=G.timeline({scrollTrigger:{trigger:'.street .art',start:'top 72%',toggleActions:'play pause resume reset'},repeat:-1,repeatDelay:3});p.set(w,{opacity:0},0).fromTo('.postie',{x:-160-B0},{x:W-B0,duration:N*1.1,ease:'none'},0).fromTo('.postie',{y:0},{y:-34,duration:.55,repeat:N*2-1,yoyo:true,ease:'sine.inOut'},0);
    w.slice(0,N).forEach((e,i)=>p.fromTo(e,{opacity:0,scale:.6},{opacity:1,scale:1,duration:.5,ease:land},(x0+i*st+(ph?170:180))/(W+160)*N*1.1));p.to({},{duration:2});

    /* 8 */
    if(!touched){light(0,true);ScrollTrigger.create({trigger:'#wall',start:'top 55%',once:true,onEnter:()=>{if(!touched){light(.5)}}})}

    /* 9: the key turns, and the blind over each screen rolls up */
    const c=G.timeline({scrollTrigger:once('.devices',ph?'top 70%':'top 60%')});$$('.lock').forEach((e,i)=>{const key=$('.k',e),t=i*.4;c.fromTo(e,{yPercent:0},{yPercent:-101,duration:.8,ease:'power3.inOut'},1.15+t).fromTo(key,{x:-90,rotation:0,opacity:0},{x:0,opacity:1,duration:LAND,ease:land},.2+t).to(key,{rotation:-14,duration:.16,repeat:1,yoyo:true},.85+t)});

    /* 10 */
    const z10=G.timeline({scrollTrigger:once('.start','top 45%')});
    $$('.lands').forEach((e,i)=>z10.fromTo(e,{y:-460,x:i%2?120:-120,opacity:0},{y:0,x:0,opacity:1,duration:.6,ease:'power3.out'},.2+i*.14));
  });
  ScrollTrigger.refresh();
};
$$('.lock').forEach(e=>e.innerHTML='<div class="k">'+Scenes.key()+'</div>');
draw();phone.addEventListener('change',draw);
document.fonts?.ready.then(()=>{level();moves&&ScrollTrigger.refresh()});addEventListener('load',()=>{level();moves&&ScrollTrigger.refresh()});
}
