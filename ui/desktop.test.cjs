'use strict';
// Run inside the lab's private PID, desktop and network namespaces only.
const fs = require('node:fs');
const assert = require('node:assert/strict');
const {chromium} = require('playwright');
const {bind, address} = require('/app/ui/bridge.cjs');

const backend=process.env.WW_BACKEND;
const desktop=process.env.WW_DESKTOP;
const sessions={wayland:['GNOME','KDE','COSMIC','Mutter'],x11:['i3','LXDE','Xfce','Openbox','Xfwm4']};
assert(['wayland','x11'].includes(backend) && sessions[backend].includes(desktop));
assert(process.getuid()>0 && process.env.HOME==='/tmp/home');
assert.deepEqual(fs.readFileSync('/proc/net/dev','utf8').trimEnd().split('\n').slice(2)
 .map(row=>row.split(':')[0].trim()),['lo']);
assert.equal(fs.readFileSync('/proc/net/route','utf8').trim().split('\n').length,1);
assert(backend==='wayland'?process.env.WAYLAND_DISPLAY:process.env.DISPLAY);
assert.equal(fs.realpathSync('/app/ui/bridge.cjs'),'/app/ui/bridge.cjs');

function processes(ids){
 const rows = [];
 for(const id of fs.readdirSync('/proc').filter(s=>/^\d+$/.test(s))){
  if(ids&&!ids.has(Number(id)))continue;
  try{
   const cmd=fs.readFileSync('/proc/'+id+'/cmdline','utf8').split('\0');
   const status=fs.readFileSync('/proc/'+id+'/status','utf8');
   rows.push({id:Number(id),cmd,status});
  }catch{}
 }
 return rows;
}
async function run(){
 const browser=await chromium.launch({
  executablePath:'/usr/lib64/chromium-browser/chromium-browser',chromiumSandbox:true,headless:false,
  args:['--disable-background-networking','--no-default-browser-check','--disable-sync',
        '--ozone-platform='+backend,'--window-size=1280,860','--enable-automation']
 });
 let dispose;
 try{
  const context=await browser.newContext({acceptDownloads:false,offline:true,serviceWorkers:'block',viewport:null});
  const errors=[];
  const page=await context.newPage();
  page.setDefaultTimeout(4500);
  context.on('page',p=>{errors.push('popup');p.close().catch(()=>{})});
  context.on('weberror',()=>errors.push('script error'));
  context.on('console',m=>{if(m.type()==='error')errors.push('console error')});
  await context.route('**/*',route=>{
   if(route.request().url()===address)return route.continue();
   errors.push('request');
   return route.abort();
  });
  dispose=await bind(page,address);
  const ready=()=>page.waitForSelector('#app:not([aria-busy]) #shield');
  const click=async selector=>{await page.locator(selector).click();await ready()};
  await page.goto(address);
  await ready();
  const metrics=await page.evaluate(()=>[screen.width,screen.height,innerWidth,innerHeight,devicePixelRatio]);
  console.log('Chromium', browser.version(),desktop,backend,'screen and client',JSON.stringify(metrics));
  assert(metrics[2]>=320 && metrics[3]>=320);
  assert.equal(await page.locator('#security').count(),0);
  const cdp=await browser.newBrowserCDPSession();
  const actual=(await cdp.send('Browser.getBrowserCommandLine')).arguments;
  const roles=(await cdp.send('SystemInfo.getProcessInfo')).processInfo;
  await cdp.detach();
  console.log('Browser backend',actual.filter(k=>k.includes('ozone-platform')));
  assert(actual.includes('--ozone-platform='+backend));
  assert(!actual.some(s=>s.startsWith('--headless')||s.includes('no-sandbox')));
  const ids=new Set(roles.filter(p=>p.type.toLowerCase()==='renderer').map(p=>p.id));
  const content=processes(ids);
  assert.equal(content.length,ids.size);
  assert(content.length>0);
  for(const row of content){
   assert(!row.cmd.includes('--no-sandbox'));
   assert.match(row.status,/^Seccomp:\s+2$/m);
   assert.match(row.status,/^NoNewPrivs:\s+1$/m);
  }
  console.log('Sandboxed renderers with Seccomp=2 and NoNewPrivs=1',content.length);
  const shot=async label=>{
   if(process.env.WW_SHOTS!=='/shots')return;
   await page.evaluate(()=>document.fonts.ready);
   await page.screenshot({path:'/shots/'+desktop+'-'+label+'.png'});
  };
  const geometry=()=>page.evaluate(()=>{
   const host=document.querySelector('.host');
   const controls=['#flip','#back','#next','#home','#security','#address','#container','#shield','#menu'];
   const boxes=controls.map(sel=>document.querySelector(sel).getBoundingClientRect());
   return boxes.every((box,i)=>box.width>0 && box.x>=0 && box.right<=innerWidth+1 &&
       boxes.slice(0,i).every(other=>other.right<=box.left||other.bottom<=box.top||
         box.right<=other.left||box.bottom<=other.top)) &&
     document.documentElement.scrollHeight===innerHeight && host.scrollWidth===host.clientWidth &&
     document.querySelector('.toolbar').scrollWidth<=document.querySelector('.toolbar').clientWidth+1;
  });
  const seen=new Map();
  let inspections=0;
  async function inspect(host,kind){
   await page.waitForSelector('#security.'+kind);
   await click('#security');
   assert.equal(await page.locator('#security').getAttribute('aria-expanded'),'true');
   const facts=await page.locator('.facts .fact b').allTextContents();
   assert.equal(facts.length,6);
   assert.equal(facts[0],'TLS 1.3');
   assert.equal(facts[1],host);
   assert.equal(facts[2],'WEBwarden Lab CA');
   assert.match(facts[3],/ UTC$/);
   assert.match(facts[4],/ UTC$/);
   assert.match(facts[5],/^[a-f0-9]{64}$/);
   if(seen.has(host))assert.equal(seen.get(host),facts[5]);
   seen.set(host,facts[5]);
   inspections++;
   assert(await geometry());
   if(inspections===1)await shot('certificate');
   assert.equal(await page.evaluate(()=>[...document.querySelectorAll('body,.toolbar,.panel,.facts')].every(e=>e.scrollWidth<=e.clientWidth+1)),true);
   await page.keyboard.press('Escape');
   assert.equal(await page.locator('#security').getAttribute('aria-expanded'),'false');
   assert.equal(await page.locator(':focus').getAttribute('id'),'security');
  }
  await click('#tab2');await inspect('journal.example','green');
  await click('#shield');await click('#level0');
  assert.equal(await page.locator('#shield').innerText(),'1');
  await click('#tab3');await inspect('mail.example','green');
  assert.equal(await page.locator('#shield').innerText(),'3');
  await click('#flip');await page.waitForSelector('#app.vertical');
  await click('#tab4');await inspect('agenda.example','green');
  await click('#tab2');await inspect('journal.example','green');
  assert.equal(await page.locator('#shield').innerText(),'1');
  await click('#prefs');await click('#pickdark');
  assert.equal(await page.locator('body').evaluate(e=>getComputedStyle(e).backgroundColor),'rgb(0, 0, 0)');
  await click('#dismiss');
  for(const [id,host,kind] of [[5,'review.example','amber'],[6,'malware.example','red'],[7,'transfer.example','red']]){
   await click('#address');await click('#go'+id);
   assert.equal(await page.locator('.warning .destination').innerText(),host);
   assert(await page.evaluate(()=>{
    const button=document.querySelector('#returnSafe');
    const box=button.getBoundingClientRect();
    const area=document.querySelector('.content').getBoundingClientRect();
    return box.top>=area.top && box.bottom<=area.bottom &&
      button.contains(document.elementFromPoint(box.x+box.width/2,box.y+box.height/2));
   }),'Safe return must be visible before automation can scroll the page');
   if(id===7)await shot('transfer');
   assert.equal(await page.locator(':focus').getAttribute('id'),'returnSafe');
   await inspect(host,kind);
   await click('#shield');
   assert.equal(await page.locator('.level').count(),0);
   await click('#dismiss');await click('#returnSafe');
   await inspect('journal.example','green');
  }
  await click('#locale');
  await click('#flip');await page.waitForSelector('#app.horizontal');
  for(const [id,host] of [[3,'studio.example'],[4,'notes.example']]){
   await click('#address');await click('#go'+id);
   await inspect(host,'green');
  }
  assert.equal(seen.size,8);assert.equal(new Set(seen.values()).size,8);
  await click('#prefs');await click('#picklight');
  assert.equal(await page.locator('body').evaluate(e=>getComputedStyle(e).backgroundColor),'rgb(255, 255, 255)');
  await click('#picksystem');await click('#dismiss');
  await click('#tab3');await click('#container');
  await page.locator('#containerDefault').selectOption('enhanced');await ready();
  await click('#tab4');await click('#shield');
  assert.equal(await page.locator('#level3').getAttribute('aria-pressed'),'true');
  await click('#scopesite');await click('#level0');
  await click('#container');await click('#ctx2');await click('#shield');
  assert.equal(await page.locator('#level0').getAttribute('aria-pressed'),'true');
  await click('#level1');
  assert.equal(await page.locator('#shield').innerText(),'3');
  await click('#tab4');
  assert.equal(await page.locator('#shield').innerText(),'1');
  await click('#container');await click('#ctx1');
  assert.equal(await page.locator('#shield').innerText(),'3');
  await click('#tab3');await click('#shield');await shot('protection');
  await page.reload();await ready();
  assert.equal(await page.locator('#security').count(),0);
  assert.deepEqual(errors,[]);
  console.log('verified TLS 1.3 details',inspections,'unique certificates',seen.size,'warnings 3 layouts 2 themes 3 scopes 3 errors 0 unexpected requests 0');
 }finally{
  dispose?.();
  await browser.close();
 }
 const leftovers=processes().filter(p=>p.cmd[0]?.includes('playwright_chromium')||p.cmd[0]?.includes('chromium-browser')||p.cmd[0]?.endsWith('/controls'));
 console.log('live Chromium and Rust processes after close',leftovers.length);
 assert.equal(leftovers.length,0);
}
run().catch(error=>{console.error(error.stack?.slice(0,1300));process.exitCode=1});
