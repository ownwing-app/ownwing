// The motion of ownwing.app's home. Scenes arrive finished; this decides where they start, and it turns a scroll into
// one action: the next thing happens in the section you are in, or the next section comes (§ The scroll, at the end).
// With reduced motion every scene stays finished and the page simply scrolls.
import gsap from 'gsap';
import Paint from './paint.js';
import Scenes from './scenes.js';
{
const $=(s,r=document)=>r.querySelector(s),$$=(s,r=document)=>[...r.querySelectorAll(s)];
const phone=matchMedia('(max-width:900px)'),still=matchMedia('(prefers-reduced-motion:reduce)');
const G=gsap,moves=!still.matches;
document.documentElement.classList.add('live');if(moves)document.documentElement.classList.add('moves')
const BLUE='#3667F6',PALE='#A9C4FF',GOLD='#FFC83D',{ease:land,D:LAND}=Paint.spring(),{clamp}=Paint;
still.addEventListener('change',()=>location.reload());

/* pictures */
const FILES=[['p01','IMG_0412.jpg','3.1 MB'],['p02','IMG_0415.jpg','2.8 MB'],['p03','IMG_0419.heic','1.9 MB'],['p04','IMG_0420.jpg','3.4 MB'],['p05','IMG_0433.jpg','2.2 MB'],['p06','IMG_0434.mov','48 MB'],['p07','IMG_0441.jpg','3.0 MB'],['p08','IMG_0452.heic','2.1 MB'],['p09','IMG_0458.jpg','2.7 MB'],['p10','IMG_0460.jpg','3.3 MB'],['p11','IMG_0467.heic','1.8 MB'],['p12','IMG_0471.jpg','2.9 MB']];
const sheet='<svg viewBox="0 0 48 58" aria-hidden="true"><path d="M4 4H31L44 17V54H4Z M31 4V17H44" fill="#fff" stroke="#14183D" stroke-width="5" stroke-linejoin="round"/></svg>';
$('#wall').innerHTML=`<ul>${FILES.map(f=>`<li><img src="/photos/${f[0]}.webp" alt="" width="320" height="320"></li>`).join('')}</ul><ul class="files">${FILES.map(f=>`<li>${sheet}<span>${f[1]}</span><small>${f[2]}</small></li>`).join('')}</ul>`;
$('#wall').insertAdjacentHTML('beforeend','<p class="path"><code>/users/alice/Photos/2026/03 Lisbon/</code></p>');
$$('[data-room]').forEach(e=>e.innerHTML=Scenes.rooms[e.dataset.room]());
$('#s-make').innerHTML=Scenes.tap();$('.fetch .bird').innerHTML=Scenes.fetch();$('#s-night').innerHTML=Scenes.night();$('#s-family').innerHTML=Scenes.family();$('#s-rent').innerHTML=Scenes.rent();$('#s-safe').innerHTML=Scenes.safe();

/* the paint: one flat colour per section, with a straight edge */
const scene=n=>$(`[data-scene=${n}]`),hostOf=n=>$('.stick',scene(n))||scene(n),paint={};
for(const[n,c]of[['hero',BLUE],['ask','#9A7BFF'],['rent','#C8CDDC'],['moving',BLUE],['plumbing',BLUE],['rooms',BLUE],['make','#FF9A3D'],['street',PALE],['night',GOLD],['keys',PALE],['safe',GOLD],['start',BLUE]])paint[n]=Paint.on(hostOf(n),c);
$$('.night [data-cut]').forEach(paint.night.cut);
// from a scene's own units to pixels of its section
const place=(n,x,y)=>{const m=$('#s-'+n+' svg').getScreenCTM(),r=hostOf(n).getBoundingClientRect();return{x:x*m.a+m.e-r.left,y:y*m.d+m.f-r.top,k:m.a}};
const ground=n=>place(n,0,Scenes.GROUND[n](phone.matches)).y;
// words that change letter by letter, each tipping up from below
const say=(box,t)=>{if(box.dataset.t===t)return;box.dataset.t=t;$$('b',box).forEach(b=>{b.innerHTML=[...t].map((c,i)=>`<i style="--i:${i}">${{' ':'&nbsp;','<':'&lt;','&':'&amp;'}[c]??c}</i>`).join('')});box.classList.add('tip')};
// a number rolls only the digits that changed
const roll=(sel,n)=>$$(sel).forEach(e=>{const was=e.dataset.n??e.textContent,now=String(n);if(was===now&&e.dataset.n)return;e.dataset.n=now;e.innerHTML=[...now].map((c,i)=>`<span${was.length===now.length&&was[i]===c?'':' class="roll"'}>${c}</span>`).join('')});
const NAME={photo:'Photos',file:'Files',cal:'Calendar',note:'Notes',todo:'Reminders',who:'Contacts'};

// a drop of colour sits on the choice that is on
const drop=(box,el)=>{const d=$('.blob',box);if(!el)return d.style.setProperty('--s',0);d.style.setProperty('--x',el.offsetLeft+'px');d.style.setProperty('--w',el.offsetWidth+'px');d.style.setProperty('--s',1)};

/* what is on screen */
const seen=new IntersectionObserver(es=>es.forEach(e=>e.target.classList.toggle('on',e.isIntersecting)),{rootMargin:'0px'});$$('section').forEach(s=>seen.observe(s));

/* 2: ask, and Owen flies off and comes back with the answer. The ground takes the colour of the app it came from */
const asks=$$('[data-ask]'),answers=$$('.answer'),asked=$('.asked span'),fetch=$('.fetch'),ROOM=['#9A7BFF','#FF6152','#2DBE8D'];let asking;
const answer=i=>{answers.forEach((e,k)=>{e.hidden=k!==i});paint.ask.color(ROOM[i])};
const ask=i=>{asking?.kill();asks.forEach((b,k)=>b.setAttribute('aria-pressed',k===i));const q=asks[i].dataset.ask,o={n:0};
  if(!moves){asked.textContent=q;return answer(i)}
  asked.textContent='\u00a0';fetch.classList.remove('fly');
  asking=G.timeline().to(o,{n:q.length,duration:q.length*.024,ease:'none',onUpdate:()=>{asked.textContent=q.slice(0,Math.round(o.n))||'\u00a0'}},.1)
   .call(()=>fetch.classList.add('fly')).to(fetch,{x:innerWidth*.7,y:-220,rotation:-12,duration:.6,ease:'power2.in'})
   .call(()=>answer(i)).set(fetch,phone.matches?{x:-innerWidth,y:-60,rotation:8}:{x:-140,y:-scene('ask').offsetHeight,rotation:16}).to(fetch,{x:0,y:0,rotation:0,duration:.9,ease:'power3.out'},'>.05').call(()=>fetch.classList.remove('fly'),null,'>-.25')};
// a choice and a scroll are the same thing: the button goes to the stop that asks it
asks.forEach((b,i)=>b.addEventListener('click',()=>{$('.answers').setAttribute('aria-live','polite');snap?go(stopOf('ask',i)):ask(i)}));

/* 4: Tap builds the app you type */
const tower=$('#tower'),TINT=['#FF9A3D','#A9C4FF','#EE5596'];let built=0,job;
const build=name=>{
  job?.progress(1);const tint=TINT[built++%3],big=$('.make .giant'),old=tower.firstElementChild;
  tower.insertAdjacentHTML('beforeend',`<g>${Scenes.fitted(tint)}</g>`);const now=tower.lastElementChild,g=$('.fresh',now);$('.ini',g).textContent=name[0].toUpperCase();
  $('#slug').textContent=name.toLowerCase().trim().replace(/[^\p{L}\p{N}]+/gu,'-').replace(/^-|-$/g,'')||'my-app';
  const show=()=>{old?.remove();paint.make.color(tint);say(big,name);big.style.fontSize=Math.min(big.offsetHeight*.86,big.offsetWidth/(name.length*.56))+'px'};
  if(!moves)return show();
  // the window slides into its frame; three strikes of the hammer, and it lights
  const arm='.tapper .arm',hits=[.72,1.04,1.36],lit=hits[2]+.1;job=G.timeline();
  if(old)job.to($('.fresh',old),{y:70,rotation:-16,opacity:0,svgOrigin:'0 0',duration:.3,ease:'power2.in'},0);
  job.fromTo('.tapper',{x:90},{x:0,duration:.45,ease:'power3.out'},0).fromTo(g,{x:90,y:-120,rotation:24,opacity:0,svgOrigin:'0 0'},{x:7,y:-3,rotation:5,opacity:1,duration:.5,ease:'power3.inOut'},.15);
  hits.forEach((t,i)=>job.fromTo(arm,{rotation:-14,svgOrigin:'0 0'},{rotation:Scenes.HIT,duration:.1,ease:'power3.in',immediateRender:false},t).to(arm,{rotation:i<2?-14:0,duration:.2,ease:'power2.out'},t+.12)
   .to(g,{x:[4,2,0][i],y:[-2,-1,0][i],rotation:[3,1,0][i],duration:.06,ease:'power2.out'},t+.1)
   .fromTo('.chips path',{opacity:1,x:0,y:0},{opacity:0,x:i=>[22,30,8][i],y:i=>[-30,-6,-44][i],duration:.26,ease:'power2.out',immediateRender:false},t+.1));
  job.call(()=>{show();navigator.vibrate?.(12)},null,lit).fromTo(g,{scale:1},{scale:1.09,duration:.09,repeat:1,yoyo:true,immediateRender:false},lit)
   .fromTo($$('.log li'),{opacity:.25,x:-8},{opacity:1,x:0,duration:.35,stagger:.28,ease:'power3.out'},.5);
};
if(moves)G.set('.chips path',{opacity:0});else $('.chips')?.remove();
$('#make').addEventListener('submit',e=>{e.preventDefault();const i=$('#idea'),v=i.value.trim();build(v||'Chores');i.value=''});
$$('.make .ideas button').forEach(b=>b.addEventListener('click',()=>build(b.textContent)));

/* 3: the house, seen from the front. The page builds its walls and windows; the roof is drawn to their width */
const home=$('.home'),all=$$('.home li'),windows=all.filter(e=>Object.keys(NAME).some(n=>e.classList.contains(n)));$('.perch').innerHTML=Scenes.perch();$('.home .door').innerHTML=Scenes.door();
const roof=()=>{const top=$('.top');top.innerHTML=Scenes.eaves(Math.round(home.clientWidth),top.clientHeight,home.clientWidth<480?12:34)};
const named=$('.named');
// the ground under the house takes the colour of a window, its name, and says what the app does; or it is OwnWing's own
const call=e=>{const k=e&&Object.keys(NAME).find(n=>e.classList.contains(n));windows.forEach(w=>w.classList.toggle('on',w===e));paint.rooms.color(k?getComputedStyle(e).getPropertyValue('--c').trim():BLUE);named.style.setProperty('--on',k?'var(--ink)':'#fff');say($('.giant',named),k?NAME[k]:'Home');$('.what',named).textContent=k?$('p',e).textContent:'Choose a window to see what the app does.'};
let ready=!moves;windows.forEach(e=>{e.addEventListener('pointerenter',v=>v.pointerType==='mouse'&&ready&&call(e));e.addEventListener('pointerleave',v=>v.pointerType==='mouse'&&ready&&call(null));e.addEventListener('click',v=>v.pointerType!=='mouse'&&ready&&call(e))});
roof();

/* 9: the light. The gold is the lantern's; its edge is the control, and the photos under it show their files */
const wall=$('#wall'),pull=$('.pull'),files=$('.files'),glow={f:.5};paint.night.cuts.push({el:files,u:files});
const lightY=f=>{const r=wall.getBoundingClientRect(),h=files.getBoundingClientRect().height,t=r.top-hostOf('night').getBoundingClientRect().top;return t+h+34-(h+74)*f};
const light=(f,snap)=>{glow.f=clamp(f,0,1);const n=Math.round(glow.f*12);paint.night.to(lightY(glow.f),snap||!!drag);if(+pull.getAttribute('aria-valuenow')!==n||!pull.dataset.on){pull.dataset.on=1;pull.setAttribute('aria-valuenow',n);pull.setAttribute('aria-valuetext',`${n} of 12 shown as files`);roll('.count',n);if(drag)navigator.vibrate?.(8)}
  const look=glow.f<.04?0:glow.f>.96?2:Math.abs(glow.f-.5)<.06?1:-1;$$('.seg button').forEach(b=>b.setAttribute('aria-pressed',+b.dataset.look===look));drop($('.seg'),$(`.seg [data-look="${look}"]`))};
let drag=null,touched=false;const grip=()=>{const r=wall.getBoundingClientRect(),h=hostOf('night').getBoundingClientRect();return r.left-h.left+r.width/2};
paint.night.after=()=>{const x=paint.night.grip??=grip();pull.style.transform=`translate(${(x-32).toFixed(1)}px,${(paint.night.level-26).toFixed(1)}px)`};
$$('.seg button').forEach(b=>b.addEventListener('click',()=>{touched=true;light([0,.5,1][+b.dataset.look])}));
for(const el of[pull,wall]){el.addEventListener('pointerdown',e=>{if(el===wall&&e.pointerType!=='mouse')return;drag={y:e.clientY,f:glow.f,moved:0};touched=true;el.setPointerCapture(e.pointerId);if(el===wall)e.preventDefault()});
  el.addEventListener('pointermove',e=>{if(!drag)return;const h=files.getBoundingClientRect().height+74;drag.moved=Math.max(drag.moved,Math.abs(e.clientY-drag.y));light(drag.f+(drag.y-e.clientY)/h)});
  for(const n of['pointerup','pointercancel'])el.addEventListener(n,()=>{drag=null})}
wall.addEventListener('click',e=>{if(e.pointerType==='mouse')return;touched=true;light((lightY(0)-(e.clientY-hostOf('night').getBoundingClientRect().top))/(lightY(0)-lightY(1)))});
pull.addEventListener('keydown',e=>{const d={ArrowUp:1,ArrowRight:1,ArrowDown:-1,ArrowLeft:-1,PageUp:4,PageDown:-4,Home:-12,End:12}[e.key];if(!d)return;e.preventDefault();touched=true;light((Math.round(glow.f*12)+d)/12)});

/* the scenes that depend on the screen's shape, and what each section does at each step: one paused timeline a section,
   with a label for the end of each step (s0, s1, s2) */
const T={};let flown=false;
// where every edge belongs, worked out again when the page changes shape
const level=()=>{const art=$('#s-hero');art.style.transform='';if(!phone.matches){const h=$('h1'),top=hostOf('hero').getBoundingClientRect().top,want=h.getBoundingClientRect().bottom-top+parseFloat(getComputedStyle(h).fontSize)*.16,g0=ground('hero'),tip=place('hero',...Scenes.chimney(false));
  // the house is as large as fits under the header
  const z=clamp((want-$('.nav').offsetHeight-16)/(g0-tip.y),.4,1);art.style.transformOrigin=`100% ${g0.toFixed(1)}px`;art.style.transform=`translateY(${(want-g0).toFixed(1)}px) scale(${z.toFixed(3)})`}paint.night.grip=null;
  for(const n of['hero','rent','moving','plumbing','make','street','safe','start'])paint[n].to(ground(n),true);
  const from=(n,e,up=0)=>paint[n].to(e.getBoundingClientRect().bottom-hostOf(n).getBoundingClientRect().top-up,true),kept=gsap.getProperty(fetch,'y');
  if(!kept)from('ask',$('.fetch .bird'),8);from('rooms',home,12);from('keys',$('#s-family'),4);roof();Paint.measure();light(glow.f,true)};
const draw=()=>{
  for(const k in T){T[k].revert();delete T[k]}const ph=phone.matches;
  for(const n of['hero','moving','plumbing','street'])$('#s-'+n).innerHTML=Scenes[n](ph);$('#s-start').innerHTML=Scenes.gathered(ph);
  $('#s-hero svg').setAttribute('preserveAspectRatio',ph?'xMidYMax meet':'xMaxYMax meet');for(const n of['moving','street','start','make','rent','safe'])$('#s-'+n+' svg').setAttribute('preserveAspectRatio','xMidYMax meet');$('#s-plumbing svg').setAttribute('preserveAspectRatio','xMidYMid meet');
  if(!moves){$('.arriving').remove();$('.postie').remove();$$('.steps li').forEach(e=>e.classList.remove('now'));$$('#s-moving .cargo').forEach(e=>e.setAttribute('opacity',0));$$('#s-plumbing .mess').forEach(e=>e.remove());level();if(!built)build('Chores');call(null);return}
  level();
  const on=(n,fn)=>{const t=T[n]=G.timeline({paused:true});fn(t);if(!('s0' in t.labels))t.addLabel('s0')};
  G.set('.win,svg .door,.load,.lands,.unroll,.paper,.key,.gate,.box,.more,.lead',{svgOrigin:'0 0'});

  /* 1: Owen brings the key, and the house lights up */
  if(flown)G.set('.arriving',{display:'none'});
  on('hero',h=>{if(flown)return;h.set('.perched',{opacity:0},0).fromTo('.arriving',{x:ph?-560:260},{x:0,duration:1.7,ease:'sine.inOut'},.2).fromTo('.arriving',{y:ph?-120:-900,rotation:ph?-6:10},{y:0,rotation:0,duration:1.7,ease:'power2.in'},.2)
     .set('.arriving',{display:'none'},1.9).set('.perched',{opacity:1},1.9)
     .fromTo('#s-hero .door',{scaleX:1},{scaleX:.32,duration:.7,ease:'power3.inOut'},2.1).fromTo('#s-hero .win',{opacity:0,scale:.6},{opacity:1,scale:1,duration:LAND,stagger:.13,ease:land},2.25).call(()=>{flown=true})});

  /* 3: the roof comes down on the walls, Owen lands on it, and the windows light one by one */
  on('rooms',j=>{j.call(()=>{ready=false;call(null)},null,0).fromTo('.top',{y:-90},{y:0,duration:LAND,ease:land},.05).fromTo('.perch',{x:-420,y:-190,opacity:0},{x:0,y:0,opacity:1,duration:.7,ease:'power3.out'},.2);
    windows.forEach((e,i)=>{const t=.6+i*.3,c=getComputedStyle(e).getPropertyValue('--c').trim();
      j.fromTo($('.pane',e),{backgroundColor:'#323B78'},{backgroundColor:c,duration:.12,ease:'none'},t).fromTo($('.pane svg',e),{opacity:0,scale:.7},{opacity:1,scale:1,duration:LAND,ease:land},t).call(()=>call(e),null,t+.02)});
    const t=.6+windows.length*.3;j.call(()=>{ready=true;call(null)},null,t+.5).fromTo('.home .door .door',{scaleX:1},{scaleX:.32,duration:.6,ease:'power3.inOut'},t+.1).fromTo('.slot .pane',{scale:1},{scale:1.06,duration:.4,repeat:3,yoyo:true,ease:'sine.inOut'},t+.6)});

  /* 5: one little app; then all the pipes it needs; then one main pipe, and every app stands on it */
  on('plumbing',q=>{const view=$('.view').dataset.at,D=k=>(i,e)=>+e.dataset[k]||0,S=$$('.says>*'),turn=(i,t)=>snap&&q.to(S[i-1],{opacity:0,y:-18,duration:.25,ease:'power2.in'},t).set(S[i-1],{visibility:'hidden'},t+.25).set(S[i],{visibility:'visible'},t+.2).fromTo(S[i],{opacity:0,y:22},{opacity:1,y:0,duration:.45,ease:'power3.out'},t+.2);
    if(snap)q.set(S.slice(1),{opacity:0,visibility:'hidden'},0);q.set('.mess,.main,.riser',{strokeDasharray:'1 1.2',strokeDashoffset:1.06},0).set('.box',{opacity:0,scale:.6},0).set('.more',{opacity:0},0).set('.lead,.owenby',{x:D('x')},0).set('.box',{y:D('y')},0)
     .fromTo('.lead',{y:-420},{y:0,duration:LAND,ease:land},.1).addLabel('s0','>');
    turn(1,'s0');q.fromTo('.view',{scale:ph?1.25:1.2,svgOrigin:view},{scale:1,svgOrigin:view,duration:1,ease:'power3.inOut'},'s0');q.fromTo('.mess',{strokeDashoffset:1.06},{strokeDashoffset:0,duration:1.5,stagger:.16,ease:'power1.inOut',immediateRender:false},'s0+=.2').to('.box',{opacity:1,scale:1,duration:.5,stagger:.16,ease:land},'s0+=1.1').addLabel('s1','>');
    turn(2,'s1');q.to('.mess',{strokeDashoffset:1.06,duration:.55,stagger:.03,ease:'power2.in'},'s1').to('.box',{y:0,duration:.7,stagger:.05,ease:'power3.inOut'},'s1+=.45').to('.lead,.owenby',{x:0,duration:.8,ease:'power3.inOut'},'s1+=.45')
     .to('.main',{strokeDashoffset:0,duration:1,ease:'power2.inOut'},'s1+=.6').to('.riser',{strokeDashoffset:0,duration:.4,stagger:.08,ease:'power2.out'},'s1+=1.2')
     .fromTo('.more',{y:-420,opacity:0},{y:0,opacity:1,duration:LAND,stagger:.12,ease:land,immediateRender:false},'s1+=1.5').addLabel('s2','>')});

  /* 6: an agent builds it at one home, it is shared, and every home adds it */
  on('street',p=>{const B0=ph?430:600,W=ph?960:1860,x0=ph?118:142,st=ph?270:330,w=$$('#s-street .own'),steps=$$('.steps li'),now=i=>()=>steps.forEach((e,k)=>e.classList.toggle('now',k===i)),lit=e=>[e,{opacity:0,scale:.6},{opacity:1,scale:1,duration:.5,ease:land,immediateRender:false}];
    p.set(w,{opacity:0},0).set('.postie',{x:-260-B0,opacity:0},0).call(now(0),null,.01).fromTo(...lit(w[0]),.5).addLabel('s0','>');
    p.call(now(1),null,'s0+=.01').to('.postie',{opacity:1,duration:.2},'s0+=.05').to('.postie',{x:x0+(ph?90:120)-B0,duration:1,ease:'power2.out'},'s0+=.05').addLabel('s1','>').call(now(1),null,'>');
    p.call(now(2),null,'s1+=.02').to('.postie',{x:W-B0,duration:w.length*.55,ease:'none'},'s1+=.05').fromTo('.postie',{y:0},{y:-34,duration:.4,repeat:w.length-1,yoyo:true,ease:'sine.inOut'},'s1+=.05');
    w.slice(1).forEach((e,i)=>p.fromTo(...lit(e),'s1+='+(.3+(i+.7)*.5)));p.to('.postie',{opacity:0,duration:.25},'s1+='+(w.length*.55-.2)).addLabel('s2','>')});

  /* 7 */
  on('rent',t=>t.fromTo('.unroll',{y:-560},{y:0,duration:2.6,ease:'power1.inOut'},.2).fromTo('.rattle',{x:0},{x:5,duration:.06,repeat:9,yoyo:true,stagger:.12,ease:'none'},.6).fromTo('#s-rent .paper',{rotation:-4},{rotation:4,duration:1.4,repeat:3,yoyo:true,ease:'sine.inOut'},.2));

  /* 8: Bill empties his beak, and each thing lights its window */
  on('moving',m=>{const word=$('.moving .giant'),F6=['photo','file','cal','note','todo','who'],gap=.42;m.call(()=>say(word,''),null,0).fromTo('.bill',{x:ph?-420:-760},{x:0,duration:.8,ease:'power2.out'},0);
    $$('.load').forEach((e,i)=>{const t=.8+i*gap;m.fromTo(e,{x:+e.dataset.x},{x:0,duration:.7,ease:'none'},t).fromTo(e,{y:+e.dataset.y},{keyframes:[{y:Math.min(+e.dataset.y,0)-(ph?90:190),ease:'power2.out',duration:.35},{y:0,ease:'power2.in',duration:.35}]},t)
      .fromTo(e,{rotation:-40,scale:.55},{rotation:0,scale:1,duration:.7,ease:'power1.inOut'},t).fromTo(e,{opacity:0},{opacity:1,duration:.05},t).call(()=>say(word,NAME[F6[i]]),null,t+.66)});
    $$('.cargo').forEach((e,i)=>m.fromTo(e,{opacity:1},{opacity:0,duration:.05},.84+[3,0,2,1][i]*gap));m.fromTo('.cheer',{x:ph?200:760},{x:0,duration:.6,ease:'power2.out'},3.3).call(()=>say(word,''),null,4.3)});

  /* 10: the key turns, and the blind over each screen rolls up */
  on('keys',c=>$$('.lock').forEach((e,i)=>{const key=$('.k',e),t=i*.35;c.fromTo(e,{yPercent:0},{yPercent:-101,duration:.8,ease:'power3.inOut'},1.05+t).fromTo(key,{x:-90,rotation:0,opacity:0},{x:0,opacity:1,duration:LAND,ease:land},.1+t).to(key,{rotation:-14,duration:.16,repeat:1,yoyo:true},.75+t)}));

  /* 11: the gate comes down, and each rule after it */
  on('safe',c=>c.fromTo('.gate',{rotation:-62},{rotation:0,duration:.9,ease:'bounce.out'},.35).fromTo('.rules li',{opacity:0,x:-20},{opacity:1,x:0,duration:.45,stagger:.16,ease:'power3.out'},.5));

  /* 12 */
  on('start',z=>$$('.lands').forEach((e,i)=>z.fromTo(e,{y:-460,x:i%2?120:-120,opacity:0},{y:0,x:0,opacity:1,duration:.6,ease:'power3.out'},.1+i*.12)));
};
$$('.lock').forEach(e=>e.innerHTML='<div class="k">'+Scenes.key()+'</div>');

/* § The scroll. Every section is as many screens long as it has steps and holds still while they pass, so each step is a
   place to stop: a finger, a key or a wheel moves one stop, and the stop says what happens. */
const root=document.documentElement,sections=$$('section[data-scene]'),nav=$('.nav');let snap=false,stops=[],here=-1,tween;
const name=e=>e.dataset.scene,stopOf=(n,k=0)=>stops.findIndex(q=>q.n===n&&q.k===k);
// what a section does at step k. Coming from above it starts from the beginning; coming back up it is as you left it
const step=(n,k,fresh)=>{if(n==='ask')return ask(k);if(n==='make')return build(['Chores','Garden log'][k]);if(n==='night')return touched||light([0,.5][k]);const t=T[n];if(!t)return;if(fresh)t.pause(0);t.tweenTo('s'+k in t.labels?'s'+k:t.duration())};
const enter=i=>{const q=stops[i],was=stops[here],first=!was||was.n!==q.n;here=i;nav.classList.toggle('away',q.n==='foot');if(q.n==='foot')return;
  if(first){nav.dataset.tone=q.el.dataset.tone||'dark';$$('#places [data-place]').forEach(a=>a.toggleAttribute('data-here',a.dataset.place===q.n))}
  // a section always plays to its own end, however you got there: s0 is a label only where there are steps
  const t=T[q.n],one=t&&q.of===1;if(one){if(first&&(!was||q.y>was.y))t.pause(0).play();else if(first)t.progress(1);return}
  step(q.n,q.k,first&&(!was||q.y>was.y))};
const measure=()=>{const H=stops.length&&snap?$('.stop').offsetHeight:0;stops.forEach(q=>{q.y=q.el?q.el.offsetTop+q.k*H:document.documentElement.scrollHeight-innerHeight})};
const nearest=()=>{let b=0;stops.forEach((q,i)=>{if(Math.abs(q.y-scrollY)<Math.abs(stops[b].y-scrollY))b=i});return b};
const go=(i,far)=>{i=clamp(i,0,stops.length-1);const to=stops[i].y,o={y:scrollY},same=stops[i].n===stops[nearest()].n;tween?.kill();root.style.scrollSnapType='none';root.style.scrollBehavior='auto';
  const end=()=>{scrollTo(0,to);root.style.scrollSnapType=root.style.scrollBehavior='';tween=null};if(far)return end();
  tween=G.to(o,{y:to,duration:same?.3:.75,ease:same?'power2.out':'power3.inOut',onUpdate:()=>scrollTo(0,o.y),onComplete:end})};
const by=d=>go((tween?here:nearest())+d);

// one push of a wheel or a trackpad is one step, whatever it sends: what follows on its own (inertia) is part of the same push
let last=0,size=0,sum=0,held=0;
addEventListener('wheel',e=>{if(!snap||e.ctrlKey||e.shiftKey||Math.abs(e.deltaX)>Math.abs(e.deltaY))return;e.preventDefault();
  const t=performance.now(),d=e.deltaY*(e.deltaMode===1?32:e.deltaMode===2?innerHeight:1),a=Math.abs(d),fresh=t-last>160||a>size*1.8+12;last=t;size=size*.6+a*.4;
  if(t<held){if(!fresh||t<held-350)return}else if(!fresh&&sum===Infinity)return;
  if(fresh)sum=0;sum+=d;if(Math.abs(sum)<18)return;const way=Math.sign(sum);sum=Infinity;held=t+850;by(way)},{passive:false});
// a finger: as soon as it has clearly gone up or down, that is the step. Left alone: two fingers, a page zoomed in,
// sideways moves, the light's handle, and pulling down at the very top (that reloads the page)
let hold=null;
addEventListener('touchstart',e=>{const t=e.touches[0];hold=snap&&e.touches.length===1&&!(visualViewport?.scale>1.01)&&!e.target.closest('input,textarea,[role=slider],.menu')?{x:t.clientX,y:t.clientY,done:false}:null},{passive:true});
addEventListener('touchmove',e=>{if(!hold||e.touches.length>1)return;const t=e.touches[0],dx=t.clientX-hold.x,dy=hold.y-t.clientY;if(!hold.done&&(Math.abs(dx)>Math.abs(dy)||(dy<0&&nearest()===0&&!tween))){if(Math.abs(dx)>8||dy<-8)hold=null;return}
  if(e.cancelable)e.preventDefault();if(!hold.done&&Math.abs(dy)>24){hold.done=true;by(Math.sign(dy))}},{passive:false});
addEventListener('keydown',e=>{if(!snap||e.defaultPrevented||e.altKey||e.ctrlKey||e.metaKey||e.target.closest('input,textarea,[role=slider]')||(e.key===' '&&e.target.closest('a,button,summary')))return;
  const d={ArrowDown:1,PageDown:1,' ':e.shiftKey?-1:1,ArrowUp:-1,PageUp:-1}[e.key];if(d){e.preventDefault();by(d)}else if(e.key==='Home'||e.key==='End'){e.preventDefault();go(e.key==='Home'?0:stops.length-1,true)}});
document.addEventListener('click',e=>{const a=e.target.closest('a[href^="#"],a[href^="/#"]');if(!a||!snap)return;const el=document.getElementById(a.hash.slice(1));if(!el)return;e.preventDefault();const n=el.dataset.scene||'hero',i=stopOf(n);history.pushState(null,'',a.hash);go(i,Math.abs(i-here)>4);$('.menu')?.removeAttribute('open')});
addEventListener('scroll',()=>{if(!stops.length)return;if(!snap)return look();const i=nearest();if(i!==here)enter(i)},{passive:true});
// without the snap: a section plays once, all of it, when it comes into view
const played=new Set,look=()=>sections.forEach(e=>{const r=e.getBoundingClientRect(),n=name(e);if(r.top<innerHeight*.6&&r.bottom>innerHeight*.4){nav.dataset.tone='dark';if(moves&&!played.has(n)){played.add(n);if(T[n])T[n].play(0);else if(n!=='night'||!touched)step(n,n==='night'?1:0,true)}}});
const shape=()=>{const at=stops[here];snap=moves&&innerHeight>=(phone.matches?520:600);root.classList.toggle('snap',snap);$$('.stop').forEach(e=>e.remove());stops=[];
  sections.forEach(el=>{const of=snap?+el.dataset.steps||1:1;el.style.setProperty('--steps',of);for(let k=0;k<of;k++){if(snap){const i=document.createElement('i');i.className='stop';i.style.top=`calc(${k}*100lvh)`;el.append(i)}stops.push({n:name(el),k,of,el})}});stops.push({n:'foot',k:0,of:1});
  draw();measure();if(!snap){here=-1;played.clear();look();return}
  const i=at?Math.max(0,stopOf(at.n,Math.min(at.k,(stops.find(q=>q.n===at.n)?.of||1)-1))):-1;if(i>=0&&at.n!=='foot')scrollTo({top:stops[i].y,behavior:'instant'});here=-1;enter(nearest())};
let w0=innerWidth,h0=innerHeight,later;
// a phone's address bar comes and goes: that is not a new shape
addEventListener('resize',()=>{const small=innerWidth===w0&&phone.matches&&Math.abs(innerHeight-h0)<130;if(small)return;clearTimeout(later);later=setTimeout(()=>{w0=innerWidth;h0=innerHeight;shape()},160)});
(document.fonts?.ready??Promise.resolve()).then(()=>{shape();const el=location.hash&&document.getElementById(location.hash.slice(1));if(el&&snap&&el.dataset.scene)go(stopOf(el.dataset.scene),true)});
addEventListener('load',()=>{if(stops.length){level();measure()}});
$('.next').addEventListener('click',()=>snap?by(1):$('#ask').scrollIntoView());
}
