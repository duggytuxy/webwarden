'use strict';
const {chromium}=require('playwright');
const {bind,address:file}=require('./bridge.cjs');
const fr=require('./fr.json');
const path=require('node:path');
const assert=require('node:assert/strict');

// These pages have no native binding. Purpose-built replies exercise the UI
// error path separately from the end-to-end session below.
async function failedSessions(context,file){
 for(const fault of ['absent','idle','lost','rejected','stale','wrongTab','malformed',
  'containerChoice','siteChoice','priority','blocked','cosmetic','risk','timeout']){
  const page=await context.newPage();
  page.setDefaultTimeout(7500);
  try{
   if(fault!=='absent')await page.addInitScript(fault=>{
    const home={risk:"none",proof:null,seq:1,id:1,site:-1,context:0,tabLevel:null,siteLevel:null,
     containerLevel:null,profile:2,level:2,source:'profile',blocked:0,cosmetic:0,
     siteChoice:2,containerChoice:2};
    window.calls=[];
    window.warden=async line=>{
     window.calls.push(line);
     if(line==='0 init')return home;
     if(line==='1 select 2'){
      const journal={...home,id:2,seq:2,site:0,context:1,blocked:3,cosmetic:1};
      if(fault==='priority')journal.tabLevel=0;
      if(fault==='risk')journal.risk='malicious';
      if(fault==='blocked')journal.blocked=1;
      if(fault==='cosmetic')journal.cosmetic=2;
      return journal;
     }
     if(fault==='timeout')return new Promise(resolve=>{window.late=resolve});
     if(fault==='rejected')throw new Error('Private diagnostic');
     const answer={...home,seq:2,profile:1,level:1,siteChoice:1,containerChoice:1};
     if(fault==='lost')window.dispatchEvent(new Event('wardendisconnected'));
     if(fault==='stale')answer.seq=1;
     if(fault==='wrongTab')answer.id=2;
     if(fault==='malformed')answer.blocked='0';
     if(fault==='siteChoice')answer.siteChoice=2;
     if(fault==='containerChoice')answer.containerChoice=answer.siteChoice=2;
     return answer;
    };
   },fault);
   await page.goto(file);
   if(fault==='idle'){
    await page.locator('#shield').waitFor();
    await page.evaluate(()=>window.dispatchEvent(new Event('wardendisconnected')));
   }else if(['priority','blocked','cosmetic','risk'].includes(fault)){
    await page.locator('#tab2').click();
    assert.deepEqual(await page.evaluate(()=>window.calls),['0 init','1 select 2']);
   }else if(fault!=='absent'){
    await page.locator('#container').click();
    await page.locator('#name').fill('Display Name');
    await page.locator('#save').click();
    await page.locator('#prefs').click();
    await page.locator('#dns2').click();
    await page.locator('#profileDefault').selectOption('essential');
    if(fault==='timeout'){
     await page.locator('#app[inert][aria-busy=true]').waitFor();
     assert.equal(await page.locator('#profileDefault').inputValue(),'balanced');
     assert.equal(await page.locator('#app button:enabled,#app input:enabled,#app select:enabled').count(),0);
     await page.keyboard.press('Escape');
     await page.locator('#tab2').evaluate(button=>button.click());
    }
    assert.deepEqual(await page.evaluate(()=>window.calls),['0 init','1 set profile essential']);
   }
   const alert=page.locator('[role=alert]');
   await alert.waitFor();
   if(fault==='timeout')await page.evaluate(()=>window.late(null));
   assert.equal(await alert.locator('p').innerText(),fr.unavailable);
   assert.equal(await page.locator('button,input,select,#shield').count(),0);
  }finally{await page.close()}
 }
}

async function run(){
 const windows=process.platform==='win32';
 const engine=windows ? {channel:'msedge'} : {executablePath:process.env.CHROMIUM || '/usr/lib64/chromium-browser/chromium-browser'};
 if(windows){
  assert.match(file,/^file:\/\/\/[A-Z]:\//);
  if(process.env.WEBWARDEN_SHOTS)assert.match(process.env.WEBWARDEN_SHOTS,/^[a-zA-Z]:\\/);
 }
 const browser=await chromium.launch({...engine,chromiumSandbox:true,headless:true,args:['--disable-background-networking','--no-default-browser-check','--disable-sync']});
 let dispose;
 try{
 const context=await browser.newContext({acceptDownloads:false,offline:true,serviceWorkers:'block',colorScheme:'light',viewport:{width:1440,height:980}});
 const errors=[];
 await context.route('**/*',route=>{
   if(route.request().url()===file)return route.continue();
   errors.push('Unexpected request');return route.abort();
 });
 context.on('weberror',()=>errors.push('Page error'));
 context.on('console',msg=>{if(msg.type()==='error')errors.push('Console error')});
 const p=await context.newPage();
 for(const suffix of ['?other','#other'])await assert.rejects(bind(p,file+suffix),/Control session unavailable/);
 if(windows)await assert.rejects(bind(p,file.replace(/^file:\/\/\/[A-Z]/,s=>s.toLowerCase())),/Control session unavailable/);
 dispose=await bind(p,file);
 p.setDefaultTimeout(7000);
 const settled=()=>p.waitForSelector('#app:not([aria-busy]) #shield');
 const click=async id=>{await p.locator('#'+id).click();await settled()};
 const reload=async()=>{await p.reload();await settled()};
 const key=k=>p.keyboard.press(k);
 const on=async id=>assert.equal(await p.locator('#'+id).getAttribute('aria-pressed'),'true');
 const selected=async id=>assert.equal(await p.locator('#tab'+id).getAttribute('aria-current'),'page');
 const snap=async label=>{
  if(!process.env.WEBWARDEN_SHOTS)return;
  await p.evaluate(()=>document.fonts.ready);
  await p.screenshot({path:path.join(process.env.WEBWARDEN_SHOTS,label+'.png')});
 };
 await p.goto(file);await settled();
 if(windows){
  await click('tab2');
  await p.locator('#security.neutral').waitFor();
  await click('security');
  assert.equal(await p.locator('.facts').count(),0);
  await reload();
 }
 assert.deepEqual(errors,[]);
 await selected(1);

 const focus=async id=>assert.equal(await p.locator(':focus').getAttribute('id'),id);
 const directRename=async (id,keyboard)=>{
  const tab=p.locator('#tab'+id);
  if(keyboard){await tab.focus();await key('Shift+F10')}
  else await tab.click({button:'right'});
  await settled();await selected(id);await focus('name');
  assert(await p.locator('#name').evaluate(input=>input.selectionStart===0&&input.selectionEnd===input.value.length));
  assert.equal(await p.locator('#name').getAttribute('aria-describedby'),'sharing');
  assert(await p.locator('#sharing').isVisible());
 };
 for(const keyboardFirst of [false,true]){
  await directRename(3,keyboardFirst);
  assert.match(await p.locator('#sharing').innerText(),/2 /);
  await p.keyboard.type('Team');await key('Enter');await key('Escape');await focus('tab3');
  await directRename(4,!keyboardFirst);
  assert.equal(await p.locator('#name').inputValue(),'Team');
  await p.keyboard.type('Discard');await key('Escape');await focus('tab4');
  assert.equal(await p.locator('.panel').count(),0);
  assert.equal(await p.locator('#container').innerText(),'Team');
  await click('flip');await click('locale');
 }
 await reload();
 await click('shield');assert.equal(await p.locator('.level').count(),0);
 await click('trySite');await click('go0');await click('shield');await on('level2');
 const counts=async (blocked,hidden)=>{
  assert.equal(await p.locator('#shield').innerText(),String(blocked));
  assert.equal(await p.locator('.number').innerText(),String(blocked));
  assert.equal(await p.locator('.cosmetic').innerText(),fr.hidden.replace('{count}',String(hidden)));
  assert.equal(await p.locator('.slot').count(),2-hidden);
 };
 await counts(3,1);
 await click('level1');await counts(3,0);
 await click('level3');await counts(3,2);
 await click('level0');await counts(1,0);
 await click('scopesite');await on('level2');
 assert(await p.locator('#reset').isDisabled());
 await click('tab2');await click('shield');await on('level2');await counts(3,1);
 await click('tab1');await click('shield');await on('level0');await click('home');
 await click('tab2');await click('container');await click('ctx3');await selected(5);
 await directRename(5,false);assert.equal(await p.locator('#sharing').innerText(),fr.temporaryName);
 await key('Escape');await focus('tab5');
 await click('shield');await on('level2');await click('level3');await on('level3');
 await click('flip');await p.emulateMedia({colorScheme:'dark'});

 await click('tab2');await click('shield');await on('level2');
 await click('tab5');await click('shield');await on('level3');await click('level0');
 await click('address');await click('go1');await click('shield');await on('level2');
 await click('back');await click('shield');await on('level2');
 await click('remove5');await selected(4);
 await click('tab1');await click('menu');await click('openPrefs');
 await on('dns0');await on('picksystem');
 await p.emulateMedia({colorScheme:'light'});

 for(const i of [1,2,3,0]){await click('dns'+i);await on('dns'+i)}
 await click('autotabs');await click('plus');await selected(6);
 assert((await p.locator('#container').innerText()).includes('6'));
 await click('tab2');await click('container');
 await key('Escape');assert.equal(await p.locator(':focus').getAttribute('id'),'container');
 await click('prefs');
 for(const theme of ['dark','light','system']){
  await click('pick'+theme);
  assert.equal(await p.evaluate(()=>getComputedStyle(document.body).backgroundColor),theme==='dark'?'rgb(0, 0, 0)':'rgb(255, 255, 255)');
 }
 await reload();await selected(1);await click('tab2');await click('container');
 const edit=async value=>p.locator('#name').fill(value);
 const label=()=>p.locator('#container').innerText();
 for(const bad of ['   ','<img src=x>', 'Name\u202e', 'Name\u200b']){
  await edit(bad);await click('save');
  assert.equal(await p.locator('#name').getAttribute('aria-invalid'),'true');
  assert.equal(await label(),fr.personal);
 }
 await edit('A'.repeat(40));assert.equal((await p.locator('#name').inputValue()).length,32);
 await edit('  Café   & Voyages  ');await key('Enter');
 assert.equal(await label(),'Café & Voyages');
 assert.match(await p.locator('.context small').innerText(),/#2$/);

 await click('shield');await on('scopetab');await on('level2');
 const source=async name=>assert.equal(await p.locator('.source').innerText(),fr.applied+' · '+name);
 await source(fr.profile);
 const choose=async (id,value)=>{
  await p.locator('#'+id).selectOption(value);await settled();
  assert.equal(await p.locator('#'+id).inputValue(),value);
 };
 await click('prefs');
 const options=async (id,values)=>assert.deepEqual(
  await p.locator('#'+id+' option').evaluateAll(items=>items.map(item=>item.value)),values);
 await options('profileDefault',['essential','balanced','enhanced']);
 assert.equal(await p.locator('#profileDefault').inputValue(),'balanced');
 await choose('profileDefault','essential');await click('shield');await source(fr.profile);await on('level1');
 await click('container');await options('containerDefault',['inherit','essential','balanced','enhanced']);
 await choose('containerDefault','balanced');
 await click('shield');await source(fr.container);await on('level2');
 await click('scopesite');await click('level3');await source(fr.siteScope);
 await click('container');await click('ctx1');await selected(5);
 await directRename(2,false);assert.match(await p.locator('#sharing').innerText(),/2 /);
 await snap('containers-horizontal');await key('Escape');await focus('tab2');
 await click('tab5');await click('shield');await on('level3');
 await source(fr.siteScope);await click('level1');await source(fr.tabScope);
 await click('scopesite');await on('level3');
 await click('flip');await p.emulateMedia({colorScheme:'dark'});
 await snap('protection-vertical');
 await click('container');await edit('Voyages');await click('save');
 await click('tab2');assert.equal(await label(),'Voyages');
 await click('shield');await on('level3');await source(fr.siteScope);
 await click('tab5');await click('shield');await on('level1');await click('reset');await on('level3');
 await click('level0');await click('address');await click('go1');await click('shield');await on('level2');await source(fr.container);
 await click('back');await click('shield');await on('level3');
 await click('container');await click('ctx2');await selected(6);await click('container');
 await edit('Voyages');await key('Enter');
 for(const id of ['ctx1','tab2','remove2'])assert.match(await p.locator('#'+id).getAttribute('aria-label'),/#2$/);
 for(const id of ['ctx2','tab6','remove6'])assert.match(await p.locator('#'+id).getAttribute('aria-label'),/#3$/);
 await click('shield');await on('level1');await source(fr.profile);
 await click('scopesite');await click('level0');await source(fr.siteScope);
 await click('tab5');await click('shield');await on('level3');
 await click('scopesite');await click('reset');await on('level2');await source(fr.container);
 await click('container');await choose('containerDefault','inherit');await click('shield');
 await on('level1');await source(fr.profile);
 await click('prefs');await choose('profileDefault','balanced');
 await click('tab2');await click('shield');await on('level2');
 await click('tab6');await click('shield');await on('level0');
 await click('container');await click('restore');assert.equal(await label(),fr.work);
 await click('ctx3');await selected(7);await click('shield');await on('level2');
 await click('scopesite');await click('level3');await click('remove7');
 await click('container');await click('ctx3');await selected(8);await click('shield');await on('level2');
 await reload();await selected(1);await click('prefs');await on('dns0');
 const providers=async expected=>assert.deepEqual(await p.locator('[id^=provider]').evaluateAll(
  buttons=>buttons.map(item=>item.id.slice(8))),expected);
 await providers([]);await click('dns1');await providers(['Alto','Nacre']);await on('providerAlto');
 await click('providerNacre');await click('dns3');await providers(['Cirrus','Nacre']);await on('providerNacre');
 await click('dns2');await providers(['Alto','Cirrus']);await on('providerAlto');await click('providerCirrus');
 await click('dns3');await on('providerCirrus');await p.emulateMedia({colorScheme:'light'});
 await snap('dns-settings');
 await click('locale');await on('providerCirrus');await click('dns0');await providers([]);
 assert.equal(await p.locator('#dns').innerText(),'DNS · System');
 assert.equal(await p.evaluate(()=>localStorage.length+sessionStorage.length),0);
 await reload();await click('tab2');assert.equal(await label(),fr.personal);
 await click('shield');await source(fr.profile);await click('container');
 await edit('W'.repeat(32));await key('Enter');
 await click('prefs');await click('dns2');await click('providerCirrus');
 let views=0;
 for(const lang of ['fr','en']){
  if(lang==='en')await click('locale');
  for(const w of [1920,1366,1024,840,560,390,320]){
   await p.setViewportSize({width:w,height:768});
   for(const axis of ['horizontal','vertical']){
    await click('pick'+axis);
    await on('pick'+axis);
    for(const mode of ['dark','light']){
     await click('pick'+mode);
     for(const panel of ['prefs','container','shield']){
      if(panel!=='prefs')await click(panel);
      if(panel==='shield')await click('scopesite');
      const bad=await p.evaluate(()=>[...document.querySelectorAll(
       'body,header,.toolbar,.panel,.group,.editor,.page,.content,.center,.work,footer'
      )].filter(o=>o.scrollWidth>o.clientWidth+1).map(o=>[o.className,o.scrollWidth,o.clientWidth]));
      assert.deepEqual(bad,[],JSON.stringify({w,lang,axis,mode,panel,bad}));
      views++;
     }
     await click('dismiss');await click('prefs');
    }
   }
  }
 }
 await click('dismiss');await click('menu');await click('openC');
 await key('Shift+Tab');
 assert.equal(await p.locator(':focus').getAttribute('id'),'menu');
 await p.setViewportSize({width:1024,height:768});
 await p.waitForSelector('.page:not([inert])');
 await p.locator('#prefs').focus();
 await p.setViewportSize({width:320,height:768});
 await p.waitForSelector('.page[inert]');
 assert.equal(await p.locator(':focus').getAttribute('id'),'dismiss');
 await key('Escape');assert.equal(await p.locator('.page').getAttribute('inert'),null);
 await reload();await selected(1);await click('prefs');await on('picksystem');await on('dns0');await on('pickhorizontal');
 assert.equal(await p.locator('#autotabs').getAttribute('aria-pressed'),'false');
 for(let i=0;i<8;i++)await click('plus');
 await click('plus');assert.equal(await p.locator('.tab').count(),12);
 await click('dismiss');await click('flip');await click('menu');await click('closeActive');
 assert.equal(await p.locator('.tab').count(),11);await selected(11);
 await click('plus');await selected(13);

 // Background closes cannot switch the current tab or clear its protection.
 await p.setViewportSize({width:1440,height:980});
 await reload();await click('tab2');await click('shield');await click('level0');
 await click('remove1');await selected(2);await on('level0');await counts(1,0);
 await click('remove3');await selected(2);await on('level0');
 await click('remove2');await selected(4);
 await click('prefs');await click('autotabs');await click('remove4');await selected(5);
 assert.equal(await label(),fr.isolated+' 5');
 await click('site3');await click('shield');await on('level2');
 await click('level0');await click('address');await click('go3');await click('shield');await on('level0');
 await click('address');await click('go4');await click('shield');await on('level2');
 await click('back');await click('next');await click('shield');await on('level2');
 await click('prefs');await click('autotabs');await click('remove5');await selected(6);
 assert.equal(await label(),fr.standard);
 await failedSessions(context,file);
 assert.deepEqual(errors,[]);
 console.log({browser:browser.version(),views,externalRequests:0,errors});
 }finally{dispose?.();await browser.close()}
}
run().catch(e=>{console.error(e);process.exitCode=1});
