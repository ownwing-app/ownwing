// The one place a value of OwnWing's look lives. `node tokens.mjs` checks every pair of colours that
// carries text; build.mjs writes tokens.json and tokens.css from here. Book: book/7-adding.md.
const hex=h=>[1,3,5].map(i=>parseInt(h.slice(i,i+2),16)),str=a=>'#'+a.map(v=>Math.round(v).toString(16).padStart(2,'0')).join('').toUpperCase();
export const mix=(a,b,t)=>{const A=hex(a),B=hex(b);return str(A.map((v,i)=>v+(B[i]-v)*t))};
const lum=h=>{const[r,g,b]=hex(h).map(v=>(v/=255)<=.04045?v/12.92:((v+.055)/1.055)**2.4);return .2126*r+.7152*g+.0722*b};
export const contrast=(a,b)=>{const[x,y]=[lum(a),lum(b)].sort((p,q)=>q-p);return(x+.05)/(y+.05)};
const until=(from,to,grounds,min)=>{for(let t=0;t<=1;t+=.02){const c=mix(from,to,t);if(grounds.every(g=>contrast(c,g)>=min))return c}throw new Error('no shade of '+from)};

export const L={ground:'#F5F7FF',surface:'#FFFFFF',well:'#EAEFFD',line:'#D9E0F5',edge:'#7E87B4',ink:'#14183D','ink-2':'#434A77','ink-3':'#5B6390'};
export const D={ground:'#0A0D26',surface:'#151A3D',well:'#20264F',line:'#2C3365',edge:'#7C86C6',ink:'#F3F5FF','ink-2':'#C3CAF0','ink-3':'#9CA5D8'};
// one bright colour per app; everything else about it is worked out
export const APPS={photos:['#FF7FA8','Photos'],files:['#36A9FF','Files'],notes:['#9A7BFF','Notes'],calendar:['#FF6152','Calendar'],reminders:['#2DBE8D','Reminders'],contacts:['#17B8C4','Contacts'],pomodoro:['#EE5596','Pomodoro']};
export const RESERVED={food:['#FF9A3D','orange'],lime:['#A3D43B','lime'],clay:['#D9A066','clay'],orchid:['#D986EA','orchid'],steel:['#8FA9CC','steel']};
const INK='#14183D',NIGHT='#0A0D26',W='#FFFFFF';
// a colour too dark to carry ink is lightened first, so any extension's one colour works
export const app=given=>{const c=until(given,W,[INK],4.5),soft=[mix(c,W,.82),mix(c,D.surface,.76)];return{piece:c,paint:[c,until(mix(c,NIGHT,.3),NIGHT,[W],5.2)],on:[INK,W],text:[until(mix(c,INK,.1),INK,[L.surface,L.ground,L.well,soft[0]],4.6),until(mix(c,W,.1),W,[D.surface,D.ground,D.well,soft[1]],4.6)],soft}};

const color=[],add=(name,light,dark,usage)=>color.push({name,value:{light,dark},usage});
const use={ground:'Page background on Home, sign-in and quiet screens.',surface:'The content sheet, cards, menus and fields on `ground`.',well:'Hover, pressed rows, search fields and quiet fills on `surface`.',line:'Hairlines between rows. Decoration only, never the only edge of a control.',edge:'Borders of fields, checkboxes and quiet buttons. 3:1 on `surface` and `ground`.',ink:'Text, outlines and the capsule of the open place, on `ground`, `surface` and `well`.','ink-2':'Secondary text on `ground`, `surface` and `well`.','ink-3':'Captions, placeholders and dates on `ground`, `surface` and `well`.'};
for(const k in L)add(k,L[k],D[k],use[k]);
add('on-ink','#FFFFFF','#14183D','Text on `ink` fills.');
add('bar','#14183D','#323B78','What floats for a moment over a page: a toast, a label.');add('on-bar','#FFFFFF','#FFFFFF','Icons and labels on `bar`.');
add('blue','#3B6CFF','#3B6CFF','OwnWing blue: the logo tile, the roof, drawings. White on it only at 24 px and up.');
add('paint','#3667F6','#2347D9','OwnWing’s main button, and the floor of its quiet pages.');add('on-paint','#FFFFFF','#FFFFFF','Text on `paint`, any size.');
add('blue-text','#2347D9','#9DB7FF','Links and OwnWing’s small icons on `ground`, `surface`, `well` and `blue-soft`.');add('blue-soft','#DCE6FF','#24306B','The wall of OwnWing’s own pages, chips and selected rows.');
add('gold','#FFC83D','#FFC83D','Keys, light, doors, text selection. Ink on it.');add('gold-soft','#FFF1CC','#4A3D1C','The ground of a warning, with `ink` text.');
add('dusk','#323B78','#323B78','The dark ground a bird can stand on.');add('rent-grey','#C8CDDC','#4A5075','Somebody else’s house. Website and films only.');
add('danger','#B4233A','#FF9CA6','Destructive words, errors, on `surface`, `ground` and `danger-soft`.');add('danger-soft','#FFE3E6','#4B1B33','The ground of an error message.');
add('success','#0B6E4F','#62D9AE','A finished state’s check and word, on `surface` and `ground`.');add('focus','#14183D','#FFC83D','The focus ring: solid, 3 px, 3 px away.');
export const all={...APPS};
const appTokens=(id,[c,n])=>{const a=app(c);add(`app-${id}`,c,c,`${n}’s logo. Never text.`);add(`app-${id}-paint`,...a.paint,`${n}’s main button, what is chosen, and the floor of a quiet page.`);add(`on-app-${id}-paint`,...a.on,`Text and icons on \`app-${id}-paint\`.`);add(`app-${id}-text`,...a.text,`${n}’s colour as text, links and thin icons on \`ground\`, \`surface\`, \`well\` and \`app-${id}-soft\`.`);add(`app-${id}-soft`,...a.soft,`Chips, selected rows and events in ${n}, with \`ink\` or \`app-${id}-text\`.`)};
for(const id in APPS)appTokens(id,APPS[id]);
for(const id in RESERVED)add(`reserved-${id}`,RESERVED[id][0],RESERVED[id][0],`Kept for a new app (${RESERVED[id][1]}). Ink on it. See Adding to the system.`);

const t=(name,value,usage)=>({name,value,usage});
export const tokens={name:'OwnWing',version:1,color:{themes:[{id:'light',name:'Day'},{id:'dark',name:'Night'}],tokens:color},
type:{families:{display:'"Gabarito", "Trebuchet MS", sans-serif',text:'"Geist", system-ui, sans-serif',ios:'-apple-system, "SF Pro Text", "Inter", system-ui, sans-serif',android:'"Google Sans Flex", "Google Sans", Roboto, system-ui, sans-serif',code:'ui-monospace, "SF Mono", Menlo, Consolas, monospace'},groups:[
{name:'Display',family:'display',styles:[
 {name:'poster',fontSize:'120px',lineHeight:.92,letterSpacing:'-0.04em',fontWeight:800,sample:'Your agentic private cloud',usage:'Website headlines, films, covers.'},
 {name:'title-1',fontSize:'64px',lineHeight:.95,letterSpacing:'-0.04em',fontWeight:800,sample:'My Drive',usage:'An app’s title, on the wall, on the web.'},
 {name:'title-2',fontSize:'40px',lineHeight:1,letterSpacing:'-0.03em',fontWeight:800,sample:'Library',usage:'The same title on phones, and big numbers.'},
 {name:'title-3',fontSize:'24px',lineHeight:1.15,letterSpacing:'-0.02em',fontWeight:800,sample:'November 2026',usage:'Section titles, dialogs.'},
 {name:'heading',fontSize:'18px',lineHeight:1.25,letterSpacing:'-0.01em',fontWeight:800,sample:'Packing for Lisbon',usage:'Card titles and app names.'},
 {name:'button',fontSize:'16px',lineHeight:1,letterSpacing:'0em',fontWeight:800,sample:'New note',usage:'Buttons, tabs, chips.'}]},
{name:'Text',family:'text',styles:[
 {name:'body',fontSize:'16px',lineHeight:1.5,fontWeight:400,sample:'Milk, eggs, basil for the dinner on Friday',usage:'Reading text.'},
 {name:'row',fontSize:'15px',lineHeight:1.35,fontWeight:500,sample:'Lease agreement.pdf',usage:'Rows, fields, menus.'},
 {name:'caption',fontSize:'13px',lineHeight:1.4,fontWeight:500,sample:'Dec 3, 2026',usage:'Dates, sizes, footers. The smallest text we set.'}]},
{name:'Code',family:'code',styles:[{name:'code',fontSize:'15px',lineHeight:1.5,fontWeight:500,sample:'npx ownwing install',usage:'Commands and addresses.'}]}]},
spacing:{tokens:[t('space-2','2px','Between Android’s segmented tiles.'),t('space-4','4px','Inside a segmented control.'),t('space-8','8px','Icon to label, title to its caption.'),t('space-12','12px','Between cards in a grid.'),t('space-16','16px','Phone page edges, inside rows.'),t('space-24','24px','Inside cards and sheets on the web.'),t('space-32','32px','Between groups.'),t('space-48','48px','Page edges on a wide screen.'),t('space-72','72px','Between sections of the website.')]},
radius:{tokens:[t('radius-piece','6px','A small flat corner next to a puzzle joint.'),t('radius-photo','10px','Photos and thumbnails.'),t('radius-field','14px','Fields and notes inside cards.'),t('radius-card','20px','Cards, menus, dialogs on a phone.'),t('radius-sheet','28px','The content sheet and bottom sheets.'),t('radius-control','99px','Everything you press: buttons, chips, search, bars.')]},
shadow:{tokens:[{name:'shadow-float',value:{light:'0 12px 32px -8px rgba(20, 24, 61, 0.28)',dark:'0 16px 40px -8px rgba(0, 0, 0, 0.6)'},usage:'Menus, dialogs and the floating bar. Nothing else.'}]},
size:{tokens:[t('size-target','44px','Smallest thing you can press on the web and iPhone.'),t('size-target-android','48px','The same on Android.'),t('size-outline','3px','The ink outline of drawings and website buttons.'),t('size-outline-app','2px','The ink outline of main buttons in web apps.')]}};

export const css=()=>{const v=(k,i)=>[...tokens.color.tokens,...tokens.shadow.tokens].map(c=>`--${c.name}:${c.value[k]}`).join(';');
 return`/* OwnWing — generated from tokens.json */\n:root,[data-theme="light"]{${v('light')}}\n[data-theme="dark"]{${v('dark')}}\n:root{${['spacing','radius','size'].flatMap(f=>tokens[f].tokens.map(c=>`--${c.name}:${c.value}`)).join(';')};${Object.entries(tokens.type.families).map(([k,f])=>`--font-${k}:${f}`).join(';')}}\n`+tokens.type.groups.flatMap(g=>g.styles.map(s=>`.${s.name}{font-family:var(--font-${g.family});font-size:${s.fontSize};line-height:${s.lineHeight};font-weight:${s.fontWeight}${s.letterSpacing?`;letter-spacing:${s.letterSpacing}`:''}}`)).join('\n')+'\n'};

export const check=()=>{const bad=[],V=Object.fromEntries(color.map(c=>[c.name,c.value]));let n=0;const pair=(a,b,min)=>{for(const th of['light','dark']){n++;const c=contrast(V[a][th],V[b][th]);if(c<min)bad.push(`${th} ${a} on ${b}: ${c.toFixed(2)} < ${min}`)}};
 for(const a of['ink','ink-2','ink-3'])for(const b of['ground','surface','well'])pair(a,b,4.5);
 for(const b of['ground','surface'])pair('edge',b,3),pair('success',b,4.5),pair('danger',b,4.5),pair('focus',b,3);
 for(const b of['ground','surface','well','blue-soft'])pair('blue-text',b,4.5);pair('danger','danger-soft',4.5);pair('ink','gold-soft',4.5);pair('ink','blue-soft',4.5);pair('on-paint','paint',4.5);pair('on-bar','bar',4.5);pair('on-ink','ink',4.5);
 for(const id in APPS){pair(`on-app-${id}-paint`,`app-${id}-paint`,4.5);pair('ink',`app-${id}-soft`,4.5);pair('ink-2',`app-${id}-soft`,4.5);for(const b of['ground','surface','well',`app-${id}-soft`])pair(`app-${id}-text`,b,4.5);n++;if(contrast(INK,APPS[id][0])<4.5)bad.push(id+' piece')}
 for(const id in RESERVED){n++;if(contrast(INK,RESERVED[id][0])<4.5)bad.push(id)}return{n,bad}};
if(process.argv[1]===new URL(import.meta.url).pathname){const r=check();console.log(`${color.length} colours, ${r.n} pairs, ${r.bad.length} fail`);r.bad.forEach(b=>console.log(' '+b));for(const id in APPS)console.log(id,JSON.stringify(app(APPS[id][0])))}
