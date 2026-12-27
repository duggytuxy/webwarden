'use strict';
const assert = require('node:assert/strict');
const path = require('node:path');
const {chromium} = require('playwright');
const {address,bind} = require('./bridge.cjs');

// Check before Playwright scrolls the target into view, including in tiled windows.
async function tiledAlerts(p,click,shot){
 let checked=0;
 for(const [id,host] of [[5,'review.example'],[6,'malware.example'],[7,'transfer.example']]){
  await click('address');
  await click('go'+id);
  for(const [width,height] of [[320,320],[320,520],[320,790],[360,640],[465,450],[466,445],[655,700],
     [656,445],[716,847],[852,445],[880,700],[881,721],[1031,540],[1280,800]]){
   await p.setViewportSize({width,height});
   const forced=width===320&&height!==320;
   await p.emulateMedia({forcedColors:forced?'active':'none'});
   const view=await p.evaluate(({hostname,forced})=>{
    const box=s=>document.querySelector(s).getBoundingClientRect();
    const safe=document.querySelector('#returnSafe');
    const area=box('.content'), b=box('#returnSafe'), host=document.querySelector('.host');
    const position=box('.destination');
    const help=box('#inspect');
    const marks=['.tab[aria-current=page]','#security','.warnMark'].map(s=>document.querySelector(s+' svg'));
    return {
     forcedPalette:matchMedia('(forced-colors: active)').matches===forced,
     systemInk:!forced ||
      marks.every(mark=>mark&&getComputedStyle(mark.querySelector('path')).stroke===getComputedStyle(mark.parentElement).color),
     focused:safe===document.activeElement,
     visible:b.top>=area.top&&b.bottom<=area.bottom&&safe.contains(document.elementFromPoint(b.x+b.width/2,b.y+b.height/2)),
     help:help.top>=area.top&&help.bottom<=area.bottom&&
      document.querySelector('#inspect').contains(document.elementFromPoint(help.x+help.width/2,help.y+help.height/2)),
     origin:host.clientWidth>0&&host.scrollWidth===host.clientWidth&&host.textContent===hostname,
     destination:position.top>=area.top&&position.bottom<=area.bottom&&
      document.querySelector('.destination').textContent===hostname,
     document:document.documentElement.scrollHeight===innerHeight,
     toolbar:['#flip','#back','#next','#home','#security','#address','#container','#shield','#menu'].every(s=>{
      const r=box(s);
      return r.width>0&&r.left>=0&&r.right<=innerWidth+1;
     })
    };
   },{hostname:host,forced});
   const mode=await p.locator('#app').getAttribute('class');
   if(id===7&&width===320&&mode==='vertical'&&await p.locator('html').getAttribute('lang')==='fr'){
    await shot('tile-'+height);
   }
   assert(Object.values(view).every(Boolean),JSON.stringify({width,height,mode,host,view}));
   checked++;
  }
  await p.keyboard.press('Enter');
  await p.waitForSelector('#security.green');
  assert.equal(await p.locator('.host').innerText(),'journal.example');
 }
 return checked;
}

async function run(){
 const browser=await chromium.launch({
  executablePath:'/usr/lib64/chromium-browser/chromium-browser',chromiumSandbox:true,
  headless:true,args:['--disable-background-networking','--no-default-browser-check','--disable-sync']
 });
 const errors=[];
 let inspected=0,tiles=0;
 try{
  for(const scale of [1,1.25,1.5,2]){
   const context=await browser.newContext({offline:true,serviceWorkers:'block',acceptDownloads:false,
    colorScheme:'light',viewport:{width:1366,height:840},deviceScaleFactor:scale});
   await context.route('**/*',route=>{
    if(route.request().url()===address)return route.continue();
    errors.push('Unexpected request');
    return route.abort();
   });
   const p=await context.newPage();
   p.setDefaultTimeout(4500);
   p.on('pageerror',()=>errors.push('Page error'));
   await assert.rejects(bind(p,address+'?other'));
   await bind(p,address);
   const settled=()=>p.waitForSelector('#app:not([aria-busy]) #shield');
   const click=async id=>{await p.locator('#'+id).click();await settled()};
   const shot=async label=>{
    if(scale!==1||!process.env.WEBWARDEN_SHOTS)return;
    await p.evaluate(()=>document.fonts.ready);
    await p.screenshot({path:path.join(process.env.WEBWARDEN_SHOTS,label+'.png')});
   };
   await p.goto(address);await settled();
   assert.equal(await p.locator('#security').count(),0);
   const old=await p.evaluate(()=>window.wardenDocument);
   await p.reload();await settled();
   await assert.rejects(p.evaluate(token=>window.wardenCommand(token,'1 select 2'),old));
   await click('tab2');
   await p.waitForSelector('#security.green');
   await click('security');
   assert.match(await p.locator('.facts').innerText(),/TLS 1\.3/);
   assert.match(await p.locator('.facts').innerText(),/journal\.example/);
   const fingerprint=await p.locator('.fact:last-child b').innerText();
   assert.match(fingerprint,/^[a-f0-9]{64}$/);
   await shot('connection-light');
   await click('tab3');await click('security');
   assert.notEqual(await p.locator('.fact:last-child b').innerText(),fingerprint);
   await click('tab2');await click('shield');await click('level0');
   for(const [index,color,host] of [[5,'amber','review'],[6,'red','malware'],[7,'red','transfer']]){
    if(index===6){await click('flip');await p.emulateMedia({colorScheme:'dark'})}
    await click('address');await click('go'+index);
    await p.waitForSelector('#security.'+color);
    assert.equal(await p.locator('.paper').count(),0);
    assert.equal(await p.locator('.warning .destination').innerText(),host+'.example');
    assert.equal(await p.locator('#shield.'+color).innerText(),'1');
    assert.equal(await p.locator(':focus').getAttribute('id'),'returnSafe');
    await shot('warning-'+host);
    await click('inspect');
    assert.equal(await p.locator('.summary.'+color).count(),1);
    assert.match(await p.locator('.facts').innerText(),/TLS 1\.3/);
    assert.equal(await p.locator('.level').count(),0);
    await click('dismiss');
    for(const width of [320,720,1280]){
     await p.setViewportSize({width,height:790});
     const fits=await p.evaluate(()=>['.toolbar','.warning','.content'].every(s=>{
      const n=document.querySelector(s);
      return n.scrollWidth<=n.clientWidth+1;
     }));
     assert(fits,'Clipped site controls');
     inspected++;
    }
    await p.setViewportSize({width:1366,height:840});
   }
   await p.emulateMedia({forcedColors:'active'});
   await click('inspect');
   assert.equal(await p.locator('.summary.red').count(),1);
   await p.keyboard.press('Escape');
   assert.equal(await p.locator(':focus').getAttribute('id'),'inspect');
   await p.emulateMedia({forcedColors:'none'});
   await click('returnSafe');
   await p.waitForSelector('#security.green');
   assert.equal(await p.locator('.host').innerText(),'journal.example');
   assert.equal(await p.locator('#shield').innerText(),'3');
   for(let language=0;language<2;language++){
    tiles+=await tiledAlerts(p,click,shot);
    await click('flip');
    tiles+=await tiledAlerts(p,click,shot);
    await click('locale');
   }
   await p.evaluate(()=>{
    const real=Date.now();
    Date.now=()=>real+90000000;
    document.dispatchEvent(new Event('visibilitychange'));
   });
   await p.waitForSelector('#security.neutral');
   await click('security');
   assert.equal(await p.locator('.facts').count(),0);
   await click('address');await click('go7');
   await p.waitForSelector('#security.red');
   await assert.rejects(p.evaluate(()=>window.warden('0 init\n1 select 1')));
   await p.waitForSelector('.connection[role=alert]');
   await context.close();
  }
  assert.deepEqual(errors,[]);
  console.log({scales:4,inspected,tiles,errors});
 }finally{await browser.close()}
}
run().catch(error=>{console.error(error);process.exitCode=1});
