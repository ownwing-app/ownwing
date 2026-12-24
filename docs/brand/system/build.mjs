// node build.mjs <out>: writes the design system (project/…), its pictures (assets/…) and a contact sheet per theme.
import {mkdirSync,writeFileSync,readFileSync,readdirSync,rmSync,statSync} from 'node:fs';import {open} from './browser.mjs';
import {tokens,css,check,APPS} from './tokens.mjs';import {appCss} from './apps.css.mjs';import * as D from './draw.mjs';import {COMPONENTS,screenHtml} from './components.mjs';
const here=new URL('.',import.meta.url).pathname,out=process.argv[2],P=out+'/project/';
const bad=check().bad;if(bad.length)throw new Error('contrast: '+bad.join(', '));
const put=(f,s)=>{mkdirSync((P+f).replace(/[^/]+$/,''),{recursive:true});writeFileSync(P+f,s)},read=f=>readFileSync(here+f,'utf8');
put('tokens.json',JSON.stringify(tokens,null,1));put('tokens.css',css().replace('/* OwnWing —','/* OwnWing design system —'));
for(const f of readdirSync(here+'book'))put(f,read('book/'+f));
const kit=read('kit.css')+'\n/* the app a part belongs to */\n'+appCss()+read('frame.css');put('components/bundle.css',kit);

/* the bundle: the flock and the drawing functions, as one script */
const fn=k=>`const ${k}=${D[k].toString()};`;
put('components/bundle.js',`/* @ds-bundle: {"format":4,"namespace":"OwnWing","components":${JSON.stringify(Object.keys(COMPONENTS).map(name=>({name})))}} */
window.OwnWing=(()=>{
${read('../flock/flock.js')}
const F=Flock,KEY=${JSON.stringify(D.KEY)},BOX=${JSON.stringify(D.BOX)};
const FREE='9 19 104 82',extra={},colour=${JSON.stringify(D.colour)};let n=0;
${['svg','own','logo','paint','steps','symbol','icon','mark','bird'].map(fn).join('\n')}
const drawHouse=${D.house.toString()};
return{Flock,mark,logo,icon,bird,paint,steps,addApp:(id,c,draw)=>{colour[id]=c;extra[id]=draw},
 lockup:(h=40)=>'<span style="display:inline-flex;align-items:center;gap:'+(h*.22).toFixed(1)+'px;color:var(--ink)">'+mark(h)+'<span style="font:800 '+(h*.8).toFixed(1)+'px/1 var(--font-display);letter-spacing:-.03em">OwnWing</span></span>',
 house:(items,o)=>{const h=drawHouse(items,o);return'<div style="position:relative;width:'+h.width+'px;max-width:100%;aspect-ratio:'+h.width+'/'+h.height+'">'+h.svg+'</div>'}};
})();
`);

/* previews and guidelines */
const FONTS='<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Gabarito:wght@500..900&family=Geist:wght@400..700&family=Google+Sans+Flex:wght@400..700&family=Inter:wght@400..700&display=swap">';
const doc=(title,body)=>`<!doctype html>\n<html lang="en"><head><meta charset="utf-8"><title>${title}</title>${FONTS}<style>body{margin:0;background:var(--ground)}</style></head><body>${body}</body></html>\n`;
const screens=read('screens.css');
for(const[name,c]of Object.entries(COMPONENTS)){
 const m=c.p.match(/^<!--screen:(\w+):([\w,]+)-->$/);
 const body=m?`<style>${screens}</style><div style="display:flex;align-items:flex-start;gap:40px">${m[2].split(',').map(s=>`<div style="flex:${s==='web'?1:'none'};border-radius:${s==='web'?0:40}px;overflow:hidden">${screenHtml(m[1],s)}</div>`).join('')}</div>`:c.p;
 put(`components/${name}/preview.html`,`<!-- @dsCard group="${c.g}" height=${c.h}${c.w?` width=${c.w}`:''}${c.sub?` subtitle="${c.sub}"`:''} -->\n`+doc(name,body));put(`components/${name}/README.md`,c.d)}

/* the cover */
const tile=(x,y,w,c)=>`<rect class="${c}" x="${x}" y="${y}" width="${w}" height="144"/>`,knob=(x,y,c)=>`<circle class="${c}" cx="${x}" cy="${y}" r="16"/>`;
put('components/Cover/preview.html','<!-- @dsCard height=288 -->\n'+doc('OwnWing',`<style>body{width:960px;height:288px;position:relative;overflow:hidden}.t{fill:var(--paint)}.p{fill:var(--app-photos)}.g{fill:var(--gold)}.r{fill:var(--app-reminders)}.i{fill:var(--bar)}svg{position:absolute;inset:0;display:block}div{position:absolute;left:var(--space-32);bottom:var(--space-32);width:440px}h1{margin:0;font:800 100px/.95 var(--font-display);letter-spacing:-.04em;color:var(--ink)}p{margin:var(--space-12) 0 0;font:500 14px/1.4 var(--font-text);color:var(--ink-2)}</style>
<!-- blocks: paint 240×144 (the roof), app-photos 120×144, gold 120×144, app-reminders 120×144, bar 240×144
arrangement: a flush grid of 120 × 144, blue and ink two wide, the last place left empty
pattern: geometric, modular: joints between the tiles, because "It is a puzzle: every app is a piece, and one slot is always open"
steps and radii: 120 = space-24 × 5, 144 = space-72 × 2, joints 16 = space-16, insets space-32 -->
<svg viewBox="0 0 960 288" width="960" height="288" aria-hidden="true">${tile(480,0,240,'t')}${tile(720,0,120,'p')}${tile(840,0,120,'g')}${tile(480,144,120,'r')}${tile(600,144,240,'i')}${knob(708,72,'p')}${knob(828,72,'g')}${knob(540,156,'t')}${knob(660,156,'t')}${knob(780,156,'p')}${knob(900,156,'g')}${knob(588,216,'i')}${knob(852,216,'i')}</svg><div><h1>OwnWing</h1><p>Your things, in a house of your own. The key stays with you.</p></div>`));

writeFileSync(here+'../site/mark.svg',D.logoFiles()['ownwing-mark.svg']+'\n');

/* the pictures */
const A=out+'/assets/';rmSync(A,{recursive:true,force:true});const files={Logos:{},Apps:{},Flock:{},Icons:{}};
const pic=(g,f,s)=>{mkdirSync(A+g,{recursive:true});writeFileSync(A+g+'/'+f,s);files[g][f]=1};
for(const[f,s]of Object.entries(D.logoFiles()))pic('Logos',f,s);
for(const id in APPS)pic('Apps',id+'.svg',D.iconFile(id));
const b=await open();
const F=D.F,birds={owen:F.owen(),'owen-key':F.sit(),'owen-hello':F.poses.hello(),'owen-cheers':F.poses.cheer(),'owen-thinks':F.poses.think(),'owen-sleeps':F.poses.sleep(),bill:F.bill(),tap:F.tap(),luna:F.luna(),mabel:F.mabel(),nest:F.nest(),magnus:F.magnus(),house:F.house(),key:F.key(),cloud:F.cloud(0,0)};
await b.page(400,400,async page=>{for(const[k,g]of Object.entries(birds)){await page.setContent(`<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><g id="g">${g}</g></svg>`);const q=await page.evaluate(()=>{const r=document.getElementById('g').getBBox();return[r.x,r.y,r.width,r.height]}),m=8;pic('Flock',k+'.svg',`<svg xmlns="http://www.w3.org/2000/svg" viewBox="${[q[0]-m,q[1]-m,q[2]+2*m,q[3]+2*m].map(v=>v.toFixed(0)).join(' ')}">${g}</svg>`)}});
const icons='home library memories people heart album folder video lock pin place archive trash backup bell search plus pencil check left right down recent star file text image pdf sheet grid list tag notes checklist calendar inbox flag repeat clock phone mail gear shield key server apps user share download'.split(' ');
for(const n of icons)pic('Icons',n+'.svg',D.ico(n).replace(/ class="ow-ico"| style="[^"]*"| aria-hidden="true"/g,'').replace('<svg','<svg xmlns="http://www.w3.org/2000/svg"').replaceAll('currentColor','#14183D'));
put('assets/Logos/README.md','# Logos\n\nA cloud with a padlock’s arch, a folder with a keyhole and a three-feather wing, in the flock’s ink line and flat colours. `ownwing-mark` is the logo and stands free, by day and night. `ownwing-icon` is only for a phone’s home screen. `-ink` and `-white` are one-colour line versions. Rules and sizes are in Logo.\n');
put('assets/Apps/README.md','# Apps\n\nEach app’s logo: its symbol on a tile of its `app-<name>` colour, in the flock’s ink line and flat colours. Use it in headers, lists, notifications and as the app’s icon, beside its name. In code, use `OwnWing.icon(id, height)`. In the house the same symbol stands on the app’s room.\n');
put('assets/Flock/README.md','# Flock\n\nThe birds and the things they carry, exported from the one master drawing in `components/bundle.js`. Place, turn and resize them. Never redraw or recolour them. At night they stand on `dusk` or on the paint, not on `ground`. `magnus` and grey houses belong to the website and films.\n');
put('assets/Icons/README.md','# Icons\n\nThe web’s icons, in `ink` (#14183D) as files. Inside an app, inline them so they take the text’s colour. They are from the Solar set by 480 Design, CC BY 4.0, with a 2 px line. iPhone uses SF Symbols and Android Material Symbols Rounded (Apache 2.0) for the same meanings. The open place gets the filled version.\n');
writeFileSync(out+'/assets.json',JSON.stringify(Object.entries(files).flatMap(([g,f])=>Object.keys(f).map(n=>({g,n,path:A+g+'/'+n,size:statSync(A+g+'/'+n).size}))),null,1));

/* look at every preview the way the page shows it, day and night */
const tcss=css(),bjs=readFileSync(P+'components/bundle.js','utf8');mkdirSync(out+'/look',{recursive:true});
await Promise.all([...Object.entries(COMPONENTS),['Cover',{h:288,w:960}]].flatMap(([name,c])=>['light','dark'].map(async th=>{await b.page(c.w??760,c.h,async p=>{p.on('pageerror',e=>console.log(name,e.message));
 await p.setContent(readFileSync(`${P}components/${name}/preview.html`,'utf8').replace('<html ',`<html data-theme="${th}" `).replace('<head>',()=>`<head><style>${tcss}${kit}</style><script>${bjs}</script>`),{waitUntil:'load'});await p.evaluate(()=>document.fonts.ready);
 const r=await p.evaluate(()=>[document.documentElement.scrollWidth-innerWidth,document.body.scrollHeight]);if(r[0]>1)console.log(name,'wider by',r[0]);if(!c.w&&Math.abs(r[1]-c.h)>24)console.log(name,'height',c.h,'is',r[1]);await p.screenshot({path:`${out}/look/${name}-${th}.png`});})})));
await b.close();
const size=d=>readdirSync(d,{withFileTypes:true}).reduce((s,e)=>s+(e.isDirectory()?size(d+'/'+e.name):statSync(d+'/'+e.name).size),0);
console.log(Object.keys(COMPONENTS).length,'components,',tokens.color.tokens.length,'colours,',Object.values(files).map(f=>Object.keys(f).length).join('+'),'pictures,',(size(P)/1024|0)+' KB');
