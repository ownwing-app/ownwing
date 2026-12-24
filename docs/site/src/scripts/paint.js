// The paint: each section's one flat colour, with a straight edge. It stays where it is; only the lantern's light in
// "Still just folders" is moved, by the person. Coordinates are pixels of the host element, y down.
export default (()=>{
const calm=matchMedia('(prefers-reduced-motion:reduce)'),all=[],clamp=(v,a,b)=>Math.max(a,Math.min(b,v));
// spring(bounce, response): an easing for anything that lands, and how long it takes to settle
const spring=(bounce=.42,response=.5)=>{const z=1-bounce,w=2*Math.PI/response,wd=w*Math.sqrt(1-z*z),D=6/(z*w);const ease=t=>t>=1?1:1-Math.exp(-z*w*t*D)*(Math.cos(wd*t*D)+z*w/wd*Math.sin(wd*t*D));return{ease,D}};
const on=(host,color)=>{host.insertAdjacentHTML('afterbegin','<i class="paint" aria-hidden="true"></i>');const el=host.firstChild,s={host,level:0,goal:0,cuts:[],after:null};let raf=0;
 s.color=c=>el.style.setProperty('--paint',c);s.color(color);
 const draw=()=>{el.style.top=s.level.toFixed(1)+'px';for(const c of s.cuts)c.u.style.clipPath=`inset(${(s.level-c.top).toFixed(1)}px -99px -99px)`;s.after?.()};
 // words in one colour above the edge and another below it
 s.cut=e=>{e.classList.add('cut');const u=document.createElement('span');u.className='under';u.ariaHidden='true';u.append(...[...e.cloneNode(true).childNodes]);u.querySelectorAll('a').forEach(a=>a.tabIndex=-1);e.append(u);s.cuts.push({el:e,u})};
 s.measure=()=>{const t=host.getBoundingClientRect().top;for(const c of s.cuts)c.top=c.el.getBoundingClientRect().top-t;draw()};
 s.to=(y,now)=>{s.goal=y;cancelAnimationFrame(raf);if(now||calm.matches){s.level=y;return draw()}const step=()=>{s.level+=(s.goal-s.level)*.2;if(Math.abs(s.goal-s.level)<.5)s.level=s.goal;else raf=requestAnimationFrame(step);draw()};step()};
 all.push(s);return s};
return{on,spring,clamp,measure:()=>all.forEach(s=>s.measure())};
})();
