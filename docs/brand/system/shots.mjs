// node shots.mjs <out> <theme> [names…]: draws screens in a browser, saves pictures and lists what overflows or is too small.
import {mkdirSync,writeFileSync,copyFileSync,symlinkSync,existsSync} from 'node:fs';
import {open} from './browser.mjs';import {css} from './tokens.mjs';import {appCss} from './apps.css.mjs';import {readFileSync} from 'node:fs';import {SCREENS,MOMENTS,DESKTOP} from './screens.mjs';
const EXT=process.env.EXT?await import(process.env.EXT):{SCREENS:{},css:''};
const here=new URL('.',import.meta.url).pathname,[out,theme='light',...want]=process.argv.slice(2);mkdirSync(out+'/img',{recursive:true});
if(!existsSync(out+'/img/p01.webp'))for(let i=1;i<17;i++){const f=`p${String(i).padStart(2,'0')}.webp`;copyFileSync(here+'../../site/public/photos/'+f,out+'/img/'+f)}
const style=css()+readFileSync(here+'kit.css','utf8')+appCss()+readFileSync(here+'frame.css','utf8')+readFileSync(here+'screens.css','utf8')+EXT.css;
const all={...SCREENS,...MOMENTS,...DESKTOP,...EXT.SCREENS};
const b=await open();
await Promise.all((want.length?want:Object.keys(all)).flatMap(n=>['web','ios','android'].map(async sys=>{if(sys==='web'?n in MOMENTS:n in DESKTOP)return;const s=all[n][1](sys,theme),f=`${out}/${n}-${sys}-${theme}`;
 writeFileSync(f+'.html',`<!doctype html><html lang="en"><head><meta charset="utf-8"><link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Gabarito:wght@500..900&family=Geist:wght@400..700&family=Google+Sans+Flex:wght@400..700&family=Inter:wght@400..700&display=swap"><style>body{margin:0}${style}</style></head><body>${s.html}</body></html>`);
 await b.page(s.w,s.h,async p=>{p.on('pageerror',e=>console.log(n,sys,e.message));await p.goto('file://'+f+'.html',{waitUntil:'load'});await p.evaluate(()=>document.fonts.ready);
 const r=await p.evaluate(sys=>{const bad=[],min=sys==='android'?48:44,W=innerWidth;for(const e of document.querySelectorAll('.ow *')){if(e.closest('svg')||e.closest('[aria-hidden]'))continue;const q=e.getBoundingClientRect(),c=getComputedStyle(e);if(!q.width||c.clipPath.startsWith('inset'))continue;const t=[...e.childNodes].some(n=>n.nodeType===3&&n.data.trim());
   if(t&&parseFloat(c.fontSize)<13)bad.push('small text '+e.textContent.slice(0,20));if(t&&e.scrollWidth>e.clientWidth+1&&c.display!=='inline'&&c.overflow!=='hidden')bad.push('text spills '+e.textContent.slice(0,24)+' '+e.scrollWidth+'>'+e.clientWidth);if(c.textOverflow==='ellipsis'&&e.scrollWidth>e.clientWidth)bad.push('cut '+e.textContent.slice(0,30));
   if(q.right>W+1&&!e.closest('.ow-chip'))bad.push('off the edge '+(e.className||e.tagName)+' '+Math.round(q.right));if(e.matches('button')&&!e.matches('.ow-check')&&(q.height<Math.min(min,44)-8||q.width<36))bad.push('small target '+(e.ariaLabel||e.textContent).slice(0,20)+Math.round(q.height))}return{bad:[...new Set(bad)].slice(0,8),h:document.documentElement.scrollHeight}},sys);
 if(r.h>s.h+1)r.bad.push('taller '+r.h);if(r.bad.length)console.log(n,sys,r.bad.join(' | '));await p.screenshot({path:f+'.png'});})})));
await b.close();
