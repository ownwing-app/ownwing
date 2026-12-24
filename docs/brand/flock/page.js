{
const F=Flock,{p,l,f,T,k,w,b,d,lb,m,y,g,k2,APP}=F,put=(id,vb,s,lab)=>{const n=document.getElementById(id);n.innerHTML=`<svg viewBox="${vb}" role="img" aria-label="${lab}">${s}</svg>`;return n.firstChild};
const sc=(x,yy,s,draw,fl=1)=>`<g transform="translate(${x} ${yy}) scale(${fl} 1)">${F.size(s,draw)}</g>`;
const scene=F.cloud(120,190,1.05)+F.cloud(1400,170,.95)+F.cloud(1230,320,.55)+F.cloud(520,130,.6)+sc(950,712,1.1,()=>F.house({app:'timer'}))+sc(950+214*1.1,712-242*1.1+4,.42,()=>F.luna(),-1)+p('M-200 742C160 700 300 726 420 712S760 726 900 712S1300 700 1900 734V1000H-200Z',m)+l('M120 850q30 18 60 0M850 790q30 18 60 0M1330 880q30 18 60 0',k,4)
 +sc(130,800,.7,()=>F.bill())+sc(1440,800,.66,()=>F.tap(),-1)+sc(470,872,.8,()=>F.owen({hold:1}))+sc(1190,908,.56,()=>F.nest(),-1);
const hero=put('hero','-100 40 1840 900',scene,'Bill, Owen with his key, Luna on the roof, Mabel and the chicks, and Tap by the OwnWing house'),mq=matchMedia('(max-width:700px)'),fit=()=>hero.setAttribute('viewBox',mq.matches?'260 60 930 860':'-100 40 1840 900');fit();mq.addEventListener('change',fit);
put('owen','-275 -430 700 440',F.owen({hold:1}),'Owen with his key');
put('bill','-405 -475 890 485',F.bill(),'Bill the pelican');put('tap','-425 -475 890 485',F.tap(),'Tap the woodpecker');put('luna','-445 -475 890 485',F.luna(),'Luna the owl');put('nest','-416 -475 890 485',F.nest(),'Mabel and the chicks');
put('magnus','-345 -480 790 500',sc(345,0,.95,()=>F.box())+F.magnus(),'Magnus the magpie');
put('moods','-230 -310 2220 390',[['hello','Hello'],['think','Let me think'],['cheer','It worked'],['sleep','Nothing here yet']].map(([m,t],i)=>sc(i*440,0,.62,()=>F.poses[m]())+T(t,i*440,58,32)).join('')+sc(1790,-118,.56,()=>F.fly({hold:0}))+T('On the way',1780,58,32),'Owen waving, thinking, cheering, sleeping and flying');
put('mark','-10 -118 336 128',F.key(),'The house key');
put('icon','-105 -440 370 370',`<rect x="-105" y="-440" width="370" height="370" fill="${lb}"/>`+F.owen({leg:0}),'Owen as a profile picture');
put('post','0 0 800 800',`<rect width="800" height="800" fill="${lb}"/>`+F.cloud(650,310,.7)+T('Stop paying rent',56,124,76,k,'start')+T('on your own photos.',56,202,76,k,'start')+sc(284,760,.84,()=>F.magnus())+sc(642,760,.6,()=>F.owen(),-1),'Example social post');
put('video','0 0 1280 720',`<rect width="1280" height="720" fill="${m}"/>`+F.cloud(130,120,.8)+F.cloud(1080,220,.7)+F.cloud(800,120,.5)+p('M-20 640C200 590 420 650 640 620S1080 600 1300 640V760H-20Z')+sc(330,390,.96,()=>F.fly())+T('Moving day',716,500,88,k,'start')+T('An OwnWing story',720,556,38,d,'start'),'Example opening frame of a video');
put('parts','-10 -250 1980 270',F.at(0,0,F.key())
 +['photo','file','cal','note','todo','food'].map((q,i)=>F.at(430+(i%3)*96,-184+(i>2?96:0),F.card(q))).join('')
 +F.at(1010,58,F.side())+F.at(1000,162,F.beak())+F.at(1180,200,F.eye(94,-262)+F.eye(164,-262,'happy')+F.eye(234,-262,'shut'))+F.at(1600,0,F.size(.5,()=>F.house()))+F.cloud(1850,-60,.95),'The key, the app tiles, the wing, the beak, the eye open, happy and shut, the house and the cloud');
}
