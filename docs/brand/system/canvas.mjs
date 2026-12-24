// node canvas.mjs <out>: writes the app previews as a Design canvas (project/…): one artboard per screen, system and theme.
import {mkdirSync,writeFileSync,readFileSync,copyFileSync,rmSync} from 'node:fs';
import {css,tokens} from './tokens.mjs';import {appCss} from './apps.css.mjs';import {SCREENS,MOMENTS,DESKTOP,PHOTOS} from './screens.mjs';
const EXT=process.env.EXT?await import(process.env.EXT):{SCREENS:{},css:''};
const here=new URL('.',import.meta.url).pathname,out=process.argv[2],P=out+'/project/',ds=process.env.DS,now=new Date().toISOString().slice(0,19)+'Z';rmSync(out,{recursive:true,force:true});
for(const d of['img','css','ds/ownwing'])mkdirSync(P+d,{recursive:true});
const read=f=>readFileSync(here+f,'utf8'),put=(f,s)=>writeFileSync(P+f,s);
put('ds/ownwing/tokens.json',JSON.stringify(tokens,null,1));put('ds/ownwing/tokens.css',css().replace('/* OwnWing —','/* OwnWing design system —'));put('ds/ownwing/bundle.css',read('kit.css')+appCss()+read('frame.css'));
put('css/screens.css',read('screens.css'));if(EXT.css)put('css/extensions.css',EXT.css);for(const f of PHOTOS)copyFileSync(here+'../../site/public/photos/'+f,P+'img/'+f);
const SYS={web:'Web',ios:'iPhone',android:'Android'},DAY={light:'day',dark:'night'},boards={},order=[],notes={};
const cap=s=>s[0].toUpperCase()+s.slice(1),file=(n,s,t)=>n==='home'&&s==='web'&&t==='light'?'Main.dc.html':`${cap(n)}-${s}-${DAY[t]}.dc.html`;
const board=(n,def,s,t,page,x,y,title)=>{const r=def(s,t),f=file(n,s,t),core=n in SCREENS;let h=r.html;
 // a logo on Home opens its app, and an app's mark goes home
 if(core){h=h.replace(/<a href="#" class="room (\w+)"/g,(_,k)=>`<a href="${file(k,s,t)}" class="room ${k}"`).replace('<a href="#" class="brand"',`<a href="${file('home',s,t)}" class="brand"`);
  if(s!=='web'&&n!=='home')h=h.replace(/(<div class="top">)(<svg [\s\S]*?<\/svg>)/,`$1<a href="${file('home',s,t)}" aria-label="Home" style="margin-right:auto">$2</a>`)}
 if(h.includes('{{'))throw new Error('hole in '+f);
 put(f,`<!doctype html>\n<html lang="en">\n<head>\n<meta charset="utf-8">\n<title>${title}</title>\n<script src="./support.js"></script>\n<link rel="stylesheet" href="ds/ownwing/tokens.css">\n<link rel="stylesheet" href="ds/ownwing/bundle.css">\n<link rel="stylesheet" href="css/screens.css">${n in EXT.SCREENS?'\n<link rel="stylesheet" href="css/extensions.css">':''}\n</head>\n<body>\n<x-dc>\n<helmet>\n<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Gabarito:wght@500..900&family=Geist:wght@400..700&family=Google+Sans+Flex:wght@400..700&family=Inter:wght@400..700&display=swap">\n<style>body{margin:0}</style>\n</helmet>\n${h}\n</x-dc>\n<script type="text/x-dc" data-dc-script data-props='{"$preview":{"width":${r.w},"height":${r.h}}}'>\nclass Component extends DCLogic { renderVals() { return {} } }\n</script>\n</body>\n</html>\n`);
 boards[f]={x,y,w:r.w,h:r.h,title,page,...(r.web?{expand:'fill'}:{}),...(core?{is_interactive:true}:{}),...(s==='ios'?{radius:44}:s==='android'?{radius:32}:{})};order.push(f);return r};
const note=(id,x,y,text,maxW,page)=>notes[id]={x,y:y-250,text,kind:'title1',maxW,page};
const apps=(set,t,page,cols,from=0)=>Object.entries(set).forEach(([n,[name,def]],i)=>{let x=(i%cols)*2560,y=from+(i/cols|0)*1290;note(`${page}-${n}-${DAY[t]}`,x,y,page==="extensions"?`${name}, ${DAY[t]}`:name,2322,page);for(const s of['web','ios','android'])x+=board(n,def,s,t,page,x,y,`${name}, ${SYS[s]}`).w+80});
apps(SCREENS,'light','day',2);apps(SCREENS,'dark','night',2);
let y=0;for(const s of['ios','android'])for(const t of['light','dark']){let x=0;note(`m-${s}-${t}`,x,y,`${SYS[s]}, ${DAY[t]}`,2700,'moments');for(const[n,[name,def]]of Object.entries(MOMENTS))x+=board(n,def,s,t,'moments',x,y,name).w+80;y+=1262}
{let x=0;note('drive',0,y,'OwnWing Drive on a computer',1840,'moments');for(const t of['light','dark'])for(const[n,[name,def]]of Object.entries(DESKTOP))x+=board(n,def,'web',t,'moments',x,y,name).w+80;for(const t of['light','dark'])for(const n in DESKTOP)delete boards[file(n,'web',t)].expand}
const rows=Object.keys(EXT.SCREENS).length;if(rows){apps(EXT.SCREENS,'light','extensions',1);apps(EXT.SCREENS,'dark','extensions',1,rows*1290)}
put('canvas.json',JSON.stringify({v:3,createdOnFiles:{v:1,at:now},title:'OwnWing apps in the new brand',launch:{view:'canvas',page:'day'},pages:[{id:'day',name:'Day'},{id:'night',name:'Night'},{id:'moments',name:'Quiet moments and Drive'},...(rows?[{id:'extensions',name:'Your extensions'}]:[])],boards,order,notes,designSystems:ds?[{title:'OwnWing design system',namespace:'ownwing',artifact:ds,version:process.env.DSV??null,copiedAt:now}]:[]},null,1));
console.log(order.length,'artboards');
