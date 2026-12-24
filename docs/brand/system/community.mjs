#!/usr/bin/env node
// The banner on the community apps repository's page, drawn from the master drawings:
//   node docs/brand/system/community.mjs <out.png>        (1600 x 480, at twice the pixels)
import {readFileSync} from 'node:fs';import {bird,icon} from './draw.mjs';import {chromium} from './browser.mjs';
const here=new URL('.',import.meta.url).pathname,out=process.argv[2];if(!out)throw new Error('community.mjs <out.png>');
const font=readFileSync(here+'../../launch/gallery/fonts/gabarito-latin-wght-normal.woff2').toString('base64');
const logo=readFileSync(here+'../ownwing-logo.svg').toString('base64');
const html=`<!doctype html><meta charset="utf-8"><style>@font-face{font-family:G;src:url(data:font/woff2;base64,${font});font-weight:400 900}
*{margin:0;box-sizing:border-box}body{width:1600px;height:480px;background:#A9C4FF;overflow:hidden;position:relative;color:#14183D;font-family:G}
.floor{position:absolute;left:0;right:0;bottom:0;height:76px;background:#3667F6;border-top:5px solid #14183D}.logo{position:absolute;left:84px;top:64px;height:52px}
h1{position:absolute;left:80px;top:142px;font:800 112px/1 G;letter-spacing:-.035em}p{position:absolute;left:86px;top:272px;font:600 40px/1.25 G;letter-spacing:-.01em}
.row{position:absolute;right:92px;bottom:76px;display:flex;align-items:flex-end;gap:20px}.row>*{display:block}
.slot{width:128px;height:128px;margin:0 0 -3px;border:5px dashed #14183D;border-radius:32px;display:grid;place-items:center}.tile{margin-bottom:-3px}.b{margin-right:4px;margin-bottom:-7px}</style>
<div class="floor"></div><img class="logo" src="data:image/svg+xml;base64,${logo}"><h1>Community apps</h1><p>Built by people and their agents,<br>for a home of their own</p>
<div class="row"><div class="slot"><svg width="50" height="50" viewBox="0 0 64 64"><path d="M32 8V56M8 32H56" stroke="#14183D" stroke-width="10" stroke-linecap="round"/></svg></div><div class="tile">${icon('pomodoro',134)}</div><div class="b">${bird('tap',282)}</div></div>`;
const b=await chromium.launch(process.env.CHROME?{executablePath:process.env.CHROME}:{}),p=await b.newPage({viewport:{width:1600,height:480},deviceScaleFactor:2});
await p.setContent(html);await p.evaluate(()=>document.fonts.ready);await p.screenshot({path:out});await b.close();
