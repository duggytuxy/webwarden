const root=document.querySelector('#app');
const statusLine=document.querySelector('#status');
const state={lang:1,theme:'system',layout:'horizontal',panel:'',auto:false,dns:0,provider:null,scope:'tab'};
const names=['journal','mail','agenda','music','notes'];
const hosts=['journal.example','mail.example','agenda.example','studio.example','notes.example','review.example','malware.example','transfer.example'];
const contexts=['standard','personal','work','isolated'];
const levels=['pause','essential','balanced','enhanced'];
const modes=['system','DoT','DoH','DoQ'];
const providers=[
 {name:'Alto',host:'alto.example',protocols:['DoT','DoH']},
 {name:'Cirrus',host:'cirrus.example',protocols:['DoH','DoQ']},
 {name:'Nacre',host:'nacre.example',protocols:['DoT','DoQ']}
];
const available=()=>providers.filter(p=>p.protocols.includes(modes[state.dns]));
function setProtocol(index){
 state.dns=index;
 const choices=available();
 if(!choices.includes(state.provider))state.provider=choices[0]??null;
}
const t=k=>strings[state.lang][k]??k;
const paths={
 horizontal:'M3 5h18v14H3zM3 10h18M10 5v5M16 5v5',
 vertical:'M3 5h18v14H3zM10 5v14M5.5 9h2m-2 3h2m-2 3h2',
 back:'M20 12H4m7-7-7 7 7 7',next:'M4 12h16m-7-7 7 7-7 7',go:'m9 6 6 6-6 6',
 close:'m6 6 12 12M6 18 18 6',add:'M12 4v16M4 12h16',
 home:'M3 10 12 3l9 7v11h-7v-7h-4v7H3z',
 lock:'M5 10h14v11H5zM8 10V7a4 4 0 0 1 8 0v3M12 14v3',
 search:'M18 10a7.5 7.5 0 1 1-15 0 7.5 7.5 0 1 1 15 0Zm-2.2 5.3L21 21',
 menu:'M4 6h16M4 12h16M4 18h16',
 container:'M3 7l9-5 9 5v10l-9 5-9-5zM3 7l9 5 9-5m-9 5v10M7.5 4.5l9 5',
 shield:'M12 2c2 2 6 3.6 9 4 0 8-2 12-9 16C5 18 3 14 3 6c3-.4 7-2 9-4Zm-4 9.5 3 3 5-5',
 journal:'M5 5h16v13a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V9h2m1-4v12m4-8h7m-7 4h7m-7 3h4',
 mail:'M3 5h18v14H3zm0 1 9 7 9-7',
 agenda:'M3 5h18v16H3zM3 10h18M8 3v4M16 3v4M8 14h2m4 0h2m-8 3h2',
 music:'M9 17V6l11-3v12M9 17a3.3 2.8 0 1 1-6.6 0A3.3 2.8 0 1 1 9 17Zm11-2a3.3 2.8 0 1 1-6.6 0 3.3 2.8 0 1 1 6.6 0Z',
 notes:'M4 3h16v12l-6 6H4zM14 21v-6h6M8 8h8m-8 4h4',
 dns:'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0ZM2 12h20M12 2Q3 12 12 22 21 12 12 2Z',
 light:'M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0ZM12 1v2m0 18v2M1 12h2m18 0h2M4 4l1.5 1.5m13 13L20 20M4 20l1.5-1.5m13-13L20 4',
 dark:'M21 13A9 9 0 0 1 11 3a9 9 0 0 0 10 10Z',
 system:'M2 4h20v13H2zm10 13v3m-5 0h10',
 check:'m4 12 5 5L20 6',
 options:'M4 6h7m5 0h4M4 12h3m5 0h8M4 18h9m5 0h2M16 6a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0ZM12 12a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0ZM18 18a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0Z',
 arrow:'M5 19 19 5M6 5h13v13'
};
function el(tag,cls,...children){
 const node=document.createElement(tag);
 if(cls)node.className=cls;
 node.append(...children.filter(item=>item!==null));
 return node;
}
function icon(name){
 const ns='http://www.w3.org/2000/svg';
 const svg=document.createElementNS(ns,'svg'),path=document.createElementNS(ns,'path');
 svg.setAttribute('viewBox','0 0 24 24');svg.setAttribute('aria-hidden','true');
 path.setAttribute('d',paths[name]);svg.append(path);return svg;
}
function logo(){return document.querySelector('#brand').content.firstElementChild.cloneNode(true)}
// Only the approved local document uses this bridge. A failed operation may
// already have taken effect, so retire the old view and never replay a command.
let failed=false;
function ready(node){
 return !failed&&!root.inert&&node.isConnected&&!node.disabled;
}
function unavailable(){
 if(failed)return;
 failed=true;
 root.inert=false;
 root.removeAttribute('aria-busy');
 const message=el('section','connection',logo(),el('h1','','WEBwarden'),el('p','',t('unavailable')));
 message.setAttribute('role','alert');
 root.replaceChildren(message);
 statusLine.textContent='';
}
window.addEventListener('wardendisconnected',unavailable);
async function request(command){
 root.inert=true;
 root.setAttribute('aria-busy','true');
 statusLine.textContent=t('waiting');
 for(const control of root.querySelectorAll('button,input,select'))control.disabled=true;
 let timer;
 try{
  return await Promise.race([
   window.warden(command),
   new Promise((_,reject)=>{timer=setTimeout(reject,5000)})
  ]);
 }finally{
  clearTimeout(timer);
 }
}
async function run(control,act){
 if(!ready(control))return;
 try{
  await act();
  if(failed)return;
  root.inert=false;
  root.removeAttribute('aria-busy');
  draw(control===root?'':control.id);
 }catch{
  unavailable();
 }
}
function btn(id,label,cls,act,...kids){
 const b=el('button',cls,...kids);
 b.type='button'; b.id=id; b.title=label;b.setAttribute('aria-label',label);
 b.onclick=()=>run(b,act);
 return b;
}
function pressed(b,val){b.setAttribute('aria-pressed',String(val));return b}
function control(id,key,cls,cb,symbol=key){
 return btn(id,t(key),cls,cb,icon(symbol));
}
// The UI owns display labels and a bounded history for each example tab.
// Stable numeric identities never come from the name input.
function container(id){return {id,label:''}}
const shared=[container(1),container(2),container(3)];
let serial=0;
function make(site,context){
 const id=++serial;
 return {id,context,box:shared[context]??container(id+3),history:[site],index:0};
}
const tabs=[make(-1,0),make(0,1),make(1,2),make(2,2)];
const current=()=>tabs.find(tab=>tab.id===policy.id);
const siteOf=tab=>tab.history[tab.index];
const title=tab=>siteOf(tab)<0?t('newtab'):t(names[siteOf(tab)]??risks[siteOf(tab)-5]);
const ctx=tab=>tab.box.label||t(contexts[tab.context])+(tab.context===3?' '+tab.id:'');
const identity=tab=>ctx(tab)+' · #'+tab.box.id;
const address=tab=>siteOf(tab)<0?'webwarden://home':hosts[siteOf(tab)];

// One read-only response for the active tab. WardenCore resolves all levels,
// including the site choice to show under a higher-priority tab setting.
let policy;
const fields=['seq','id','site','context','tabLevel','siteLevel','containerLevel',
 'profile','level','siteChoice','containerChoice','source','blocked','cosmetic','risk','proof'];
const sourceKeys={tab:'tabScope',site:'siteScope',container:'container',profile:'profile'};
const levelFields={tab:'tabLevel',site:'siteLevel',container:'containerLevel',profile:'profile'};
const isLevel=value=>[0,1,2,3].includes(value);
const isDefault=value=>[1,2,3].includes(value);
// Reject contradictory fields without correcting a response or calculating
// any display values locally. The fixture has four probes and two slots.
function consistent(reply){
 if(reply.containerChoice!==(reply.containerLevel??reply.profile)||
    reply.siteChoice!==(reply.siteLevel??reply.containerChoice)||
    reply.level!==reply[levelFields[reply.source]])return false;
 if(reply.tabLevel!==null&&reply.source!=='tab')return false;
 if(reply.siteLevel!==null&&['container','profile'].includes(reply.source))return false;
 if(reply.containerLevel!==null&&reply.source==='profile')return false;
 if(reply.risk!==(risks[reply.site-5]??'none'))return false;
 if(reply.risk!=='none')return reply.blocked===1&&reply.cosmetic===0&&
  reply.tabLevel===null&&reply.siteLevel===null;
 if(reply.site===-1)return reply.blocked===0&&reply.cosmetic===0&&
  reply.tabLevel===null&&reply.siteLevel===null;
 if(reply.level===0)return reply.blocked===1&&reply.cosmetic===0;
 return reply.blocked===3&&reply.cosmetic===reply.level-1;
}
async function update(command,expected,site=siteOf(expected)){
 const seq=policy?.seq??0;
 const reply=await request(seq+' '+command);
 // An unexpected reply must not be attributed to a different document.
 if(failed||!reply||Object.keys(reply).length!==fields.length||!fields.every(key=>Object.hasOwn(reply,key))||
    !Number.isSafeInteger(reply.seq)||reply.seq!==seq+1||reply.id!==expected.id||
    reply.site!==site||reply.context!==expected.context||
    !(reply.tabLevel===null||isLevel(reply.tabLevel))||
    !(reply.siteLevel===null||isLevel(reply.siteLevel))||
    !(reply.containerLevel===null||isDefault(reply.containerLevel))||
    !isDefault(reply.profile)||!isDefault(reply.containerChoice)||
    !isLevel(reply.siteChoice)||!isLevel(reply.level)||
    typeof reply.source!=='string'||!Object.hasOwn(sourceKeys,reply.source)||
    !consistent(reply))throw new Error('Invalid WardenCore response');
 if(reply.proof!==null&&!validProof(reply.proof,hosts[site]))reply.proof=null;
 policy=Object.freeze(reply);
 watchExpiry(policy);
}
async function setLevel(scope,level){
 await update('set '+scope+' '+(level===null?'reset':levels[level]),current());
 if(policy[levelFields[scope]]!==level)throw new Error('Setting was not confirmed');
}
let focusNext='';
function activate(){state.panel='';focusNext='tab'+policy.id}
async function select(tab){
 await update('select '+tab.id,tab);
 activate();
}
async function add(site=-1,context=state.auto?3:0){
 if(tabs.length>=12){state.panel='limit';return}
 await update('open '+site+' '+context,{id:serial+1,context},site);
 tabs.push(make(site,context));
 activate();
}
async function remove(tab){
 const i=tabs.indexOf(tab),active=tab===current();
 const fallback=state.auto?3:0;
 const next=active?tabs[i+1]??tabs[i-1]:current();
 const command='close '+tab.id+' '+fallback;
 if(next)await update(command,next);
 else await update(command,{id:serial+1,context:fallback},-1);
 tabs.splice(i,1);
 if(!next)tabs.push(make(-1,fallback));
 if(active)activate();
 else focusNext='tab'+policy.id;
}
async function navigate(site){
 const tab=current();
 await update('navigate '+site,tab,site);
 if(site!==siteOf(tab)){
  tab.history.splice(tab.index+1,Infinity,site);tab.index++;
  if(tab.history.length>64){tab.history.shift();tab.index--}
 }
 state.panel='';focusNext='address';
}
async function travel(step){
 const tab=current();
 await update('navigate '+tab.history[tab.index+step],tab,tab.history[tab.index+step]);
 tab.index+=step;state.panel='';
}
let opener='';
function open(name,id){
 if(state.panel===name){dismiss();return}
 if(!state.panel)opener=id;
 if(name==='shield')state.scope='tab';
 state.panel=name;focusNext='dismiss';
}
function dismiss(){state.panel='';focusNext=opener}
function tabStrip(){
 const vertical=state.layout==='vertical';
 const bar=el('nav','tabs');
 bar.setAttribute('aria-label',t('tabslist'));
 if(vertical)bar.append(el('div','eyebrow',t('tabs'),el('span','num',String(tabs.length))));
 const list=el('div','list');
 for(const tab of tabs){
  const k=siteOf(tab);
  const target=btn('tab'+tab.id,title(tab)+' · '+identity(tab),'tab',()=>select(tab),
   k<0?logo():k>=5?riskIcon(risks[k-5]):el('span','fav '+names[k],icon(names[k])),el('span','tit',title(tab)));
  const editContainer=event=>{
   event.preventDefault();
   run(target,async()=>{
    await select(tab);
    open('containers',target.id);
    focusNext='name';
   });
  };
  target.title+=' · '+t('renameShortcut');
  target.setAttribute('aria-keyshortcuts','Shift+F10');
  target.oncontextmenu=editContainer;
  target.onkeydown=event=>{
   if(event.key==='F10'&&event.shiftKey&&!event.ctrlKey&&!event.altKey&&!event.metaKey)editContainer(event);
  };
  if(tab.id===policy.id)target.setAttribute('aria-current','page');
  list.append(el('div','item c'+tab.context+(tab.id===policy.id?' active':''),target,
   btn('remove'+tab.id,t('close')+' · '+title(tab)+' · '+identity(tab),'mini',()=>remove(tab),icon('close'))));
 }
 const addBtn=btn('plus',t('newtab'),'add',()=>add(),icon('add'),vertical?t('newtab'):null);
 bar.append(list,addBtn);
 return bar;
}
function toolbar(){
 const tab=current(),k=siteOf(tab);
 const back=control('back','back','tool',()=>travel(-1));
 const next=control('next','next','tool',()=>travel(1));
 back.disabled=tab.index===0;next.disabled=tab.index===tab.history.length-1;
 const flip=control('flip','layout','tool',()=>{state.layout=state.layout==='horizontal'?'vertical':'horizontal'},state.layout==='horizontal'?'vertical':'horizontal');
 const button=btn('address',t('launch')+' · '+address(tab),'address',()=>open('sites','address'),
  k<0?logo():null,el('span','host',address(tab)));
 const addr=k<0?button:el('div','omnibox',indicator(),button);
 const container=btn('container',t('container')+' · '+identity(tab),'chip c'+tab.context,()=>open('containers','container'),icon('container'),el('span','long',ctx(tab)));
 const warning=policy.risk!=='none';
 const description=warning?t(policy.risk):t(levels[policy.level]);
 const badge=warning?' '+statusKind():policy.level===0?' paused':'';
 const shield=btn('shield',t('netbtn')+' · '+description+' · '+t('count')+' '+policy.blocked,
  'guard'+badge,()=>open('shield','shield'),icon('shield'),String(policy.blocked));
 return el('div','toolbar',flip,back,next,control('home','home','tool',()=>navigate(-1)),addr,container,shield,control('menu','menu','tool',()=>open('menu','menu')));
}
function shortcuts(){
 return el('div','shortcuts',...names.map((key,i)=>btn('site'+i,t(key),'shortcut',()=>navigate(i),el('span','tile '+key,icon(key)),t(key))));
}
function startPage(){
 const halo=el('div','halo',el('i','sat'),el('i','sat'),el('i','sat'),logo());
 const wordmark=el('h1','wordmark',el('strong','', 'WEB'),'warden');
 const search=btn('search',t('search'),'search',()=>open('sites','search'),icon('search'),t('search'),icon('arrow'));
 return el('section','start',halo,wordmark,search,shortcuts());
}
function samplePage(k){
 const key=names[k];
 const paper=el('article','paper',el('div','paperhead',el('span','tile '+key,icon(key)),el('strong','',t(key)),el('span','grow'),el('small','',t('sample'))));
 const slots=['sampleAd','samplePrompt'].slice(policy.cosmetic);
 if(slots.length)paper.append(el('div','slots',...slots.map(key=>el('small','slot',t(key)))));
 if(k===0){
  paper.append(el('div','landscape',el('div','sun'),el('div','ridge far'),el('div','ridge near'),el('div','lake'),el('div','ridge front')),
   el('strong','kicker',t('reader')),el('h1','headline',t('headline')),el('p','excerpt',t('excerpt')));
 }else {
  paper.append(el('section','example',el('span','tile '+key,icon(key)),el('h1','',t(key)),el('p','',hosts[k]),shortcuts()));
 }
 return paper;
}
function group(title,...kids){return el('section','group',el('h3','',title),...kids)}
function note(k){return el('p','note',t(k))}
function row(id,label,key,act,val,small){
 const button=btn(id,small?label+' · '+small:label,'row',act,icon(key),el('span','grow',label,small?el('small','',small):null),
  val===undefined?icon('go'):val?icon('check'):null);
 return val===undefined?button:pressed(button,val);
}
function defaults(box=false){
 // Pauses are deliberately confined to a tab or site.
 const choices=box?[null,1,2,3]:[1,2,3];
 const kind=box?'container':'profile';
 const selected=policy[levelFields[kind]];
 const field=el('select','');
 field.id=box?'containerDefault':'profileDefault';
 const scope=t(box?'containerLevel':'profileLevel');
 field.setAttribute('aria-label','NETwarden · '+scope);
 for(const level of choices){
  const text=level===null?t('profile')+' · '+t(levels[policy.profile]):t(levels[level]);
  const item=el('option','',text);
  item.value=level===null?'inherit':levels[level];
  item.selected=level===selected;
  field.append(item);
 }
 field.onchange=()=>{
  const level=choices[field.selectedIndex];
  // Keep the last confirmed choice visible until the command succeeds.
  field.selectedIndex=choices.indexOf(selected);
  if(level!==undefined)run(field,()=>setLevel(kind,level));
 };
 return el('label','defaults',el('span','',el('b','','NETwarden'),el('small','',scope)),field);
}
function options(){
 const picker=(field,keys)=>el('div','picker',...keys.map(key=>pressed(btn('pick'+key,t(key),'choice',()=>{state[field]=key},icon(key),t(key)),state[field]===key)));
 const dns=el('div','levels',...modes.map((mode,i)=>
  pressed(btn('dns'+i,t(mode),'level',()=>setProtocol(i),el('span','radio'),t(mode)),state.dns===i)));
 const providers=state.dns?group(t('provider'),el('div','choices',...available().map(item=>
  row('provider'+item.name,item.name,'dns',()=>{state.provider=item},item===state.provider,item.host))),note('strict')):null;
 const auto=pressed(btn('autotabs',t('auto'),'switch',()=>{state.auto=!state.auto},t('auto'),el('span','knob')),state.auto);
 return [group(t('theme'),picker('theme',['light','dark','system'])),
 group(t('tabs'),picker('layout',['horizontal','vertical']),auto),
 defaults(),group(t('dns'),dns,note(state.dns?modes[state.dns]+'Info':'dnsinfo')),providers];
}
function rename(tab){
 const input=el('input','name');
 input.id='name';input.maxLength=32;input.autocomplete='off';input.spellcheck=false;
 input.value=ctx(tab);input.setAttribute('aria-label',t('rename'));
 const users=tabs.filter(other=>other.box===tab.box).length;
 const scope=el('small','sharing',tab.context===3?t('temporaryName'):users===1?t('singleName'):
  t('sharedName').replace('{count}',String(users)));
 scope.id='sharing';
 input.setAttribute('aria-describedby',scope.id);
 const error=el('small','error');
 error.setAttribute('role','alert');
 const save=el('button','save',t('save'));
 save.type='button';save.id='save';save.setAttribute('aria-describedby',scope.id);
 save.onclick=()=>{
  if(!ready(save))return;
  const text=input.value.normalize('NFC').trim().replace(/ +/g,' ');
  if(text.length>32||!/^\p{L}[\p{L}\p{M}\p{N} .’'&_-]*$/u.test(text)||/\p{Default_Ignorable_Code_Point}/u.test(text)){
   input.setAttribute('aria-invalid','true');error.textContent=t('invalid');input.focus();return;
  }
  tab.box.label=text;draw('save');
 };
 input.onkeydown=e=>{if(e.key==='Enter'&&!e.isComposing)save.click()};
 const restore=btn('restore',t('restore'),'reset',()=>{tab.box.label=''},t('restore'));
 restore.disabled=!tab.box.label;
 restore.setAttribute('aria-describedby',scope.id);
 return group(t('rename'),scope,el('div','editor',input,save),error,restore);
}
function protections(details){
 const {level}=policy;
 const bySite=state.scope==='site';
 const selected=bySite?policy.siteChoice:level;
 const grid=el('div','levels',...levels.map((key,i)=>pressed(
  btn('level'+i,t(key),'level',()=>setLevel(state.scope,i),el('span','radio'),t(key)),i===selected)));
 const scope=el('div','picker scope',...['tab','site'].map(id=>pressed(
  btn('scope'+id,t(id+'Scope'),'choice',()=>{state.scope=id},t(id+'Scope')),state.scope===id)));
 const label=t(bySite?'resetSite':'resetTab');
 const reset=btn('reset',label,'reset',()=>setLevel(state.scope,null),label);
 reset.disabled=policy[levelFields[state.scope]]===null;
 const summary=el('div','total'+(level===0?' paused':''),
  el('div','',el('small','',t('count')),el('strong','',t(levels[level])),
   el('small','source',t('applied')+' · '+t(sourceKeys[policy.source])),
   el('small','cosmetic',t('hidden').replace('{count}',String(policy.cosmetic)))),
  el('strong','number',String(policy.blocked)));
 return [details,summary,group(t('scope'),scope,grid,reset,note(bySite?'siteHelp':'over')),
  bySite&&policy.tabLevel!==null?note('priority'):null,note(level===0?'manual':'levelhelp')];
}
function panel(){
 const tab=current();
 const main=el('aside','panel');
 const name=state.panel;
 const heading=name==='shield'?'NETwarden':name==='limit'?'WEBwarden':t(name);
 const top=el('div','paneltop',name==='shield'?icon('shield'):null,el('h2','grow',heading),control('dismiss','close','tool',dismiss));
 main.setAttribute('aria-label',heading);main.append(top);
 const details=el('div','context c'+tab.context,icon('container'),el('div','',el('b','',address(tab)),el('small','',identity(tab))));
 if(name==='menu'){
  main.append(row('openNew',t('newtab'),'add',()=>add()),row('openC',t('containers'),'container',()=>open('containers')),
    row('openN','NETwarden','shield',()=>open('shield')),row('openPrefs',t('options'),'options',()=>open('options')),
    row('closeActive',t('closeTab'),'close',()=>remove(tab)));
 }else if(name==='options')main.append(...options().filter(Boolean));
 else if(name==='containers'){
  main.append(details,rename(tab),defaults(true),group(t('move'),...contexts.map((key,i)=>
   row('ctx'+i,i===3?t('fresh'):shared[i].label||t(key),'container',()=>add(siteOf(tab),i),undefined,
    i===3?t('expiry'):t('named')+' · #'+shared[i].id))),note('rules'));
 }else if(name==='security'||(name==='shield'&&policy.risk!=='none')){
  main.append(...securityDetails());
 }else if(name==='shield'&&siteOf(tab)<0){
  main.append(details,note('internal'),row('trySite',t('search'),'dns',()=>open('sites')));
 }else if(name==='shield'){
  main.append(...protections(details).filter(Boolean));
 }else if(name==='sites'){
  names.forEach((key,i)=>main.append(row('go'+i,t(key),key,()=>navigate(i),undefined,hosts[i])));
  main.append(group(t('tests'),...risks.map((risk,i)=>
   row('go'+(i+5),t(risk),risk==='suspicious'?'caution':'deny',()=>navigate(i+5),undefined,hosts[i+5]))));
 }else if(name==='limit')main.append(note('limit'));
 main.append(el('div','grow'),el('small','footnote',t('sim')));
 return main;
}
// The narrow panel covers the page, including its footer controls.
const overlay=matchMedia('(max-width:880px)');
function syncOverlay(){
 const page=document.querySelector('.page');
 if(!page)return;
 const covered=Boolean(state.panel)&&overlay.matches;
 if(covered&&page.contains(document.activeElement))document.getElementById('dismiss').focus();
 page.inert=covered;
}
overlay.addEventListener('change',syncOverlay);
function draw(last=''){
 if(failed||root.inert)return;
 const oldScroll=document.querySelector('.panel')?.scrollTop||0;
 const oldPage=document.querySelector('.content')?.scrollTop||0;
 const vertical=state.layout==='vertical';
 const html=document.documentElement;
 html.dataset.theme=state.theme;
 html.lang=state.lang?'fr':'en';
 const strip=tabStrip();
 const lang=btn('locale',strings[1-state.lang].language,'lang',()=>{state.lang=1-state.lang},state.lang?'EN':'FR');
 const head=el('header','',vertical?el('div','smallbrand',logo(),el('span','',el('b','','WEB'),'warden')):strip,
  el('span','proof',el('i',''),t('offline'),el('span','version','0.0.1')),lang);
 const k=siteOf(current());
 const content=el('main','content',k<0?startPage():policy.risk!=='none'?warningPage():samplePage(k));
 const foot=el('footer','',btn('dns','DNS','footerbtn',()=>open('options','dns'),icon('dns'),'DNS · '+t(modes[state.dns])+(state.provider?' · '+state.provider.name:'')),
  el('span','grow'),btn('prefs',t('options'),'footerbtn',()=>open('options','prefs'),icon('options'),t('options')));
 const body=el('div','center',toolbar(),el('div','work',el('div','page',content,foot),state.panel?panel():null));
 root.className=state.layout;
 root.replaceChildren(head,el('div','frame',vertical?strip:null,body));
 syncOverlay();
 if(state.panel&&!focusNext)document.querySelector('.panel').scrollTop=oldScroll;
 if((!focusNext||focusNext==='dismiss'||focusNext===opener)&&last!=='back'&&last!=='next')content.scrollTop=oldPage;
 if(policy.risk!=='none'&&!state.panel&&(['address','back','next'].includes(focusNext||last)||focusNext==='tab'+policy.id)){
  content.scrollTop=0;focusNext='returnSafe';
 }
 const focus=document.getElementById(focusNext||last);
 if(focus&&!focus.disabled)focus.focus({preventScroll:true});
 else if(last)document.querySelector('.tab[aria-current]').focus({preventScroll:true});
 if(focus&&(focusNext==='returnSafe'||focusNext==='inspect'))focus.scrollIntoView({block:'nearest'});
 if(focusNext==='name'){
  focus.select();
  focus.scrollIntoView({block:'nearest'});
 }
 focusNext='';
 const selected=document.querySelector('.tab[aria-current]');
 selected.scrollIntoView({block:'nearest',inline:'nearest'});
 statusLine.textContent=[title(current()),ctx(current()),policy.risk==='none'?t(levels[policy.level]):t(policy.risk),t(modes[state.dns]),state.provider?.name].filter(Boolean).join(', ');
}
document.addEventListener('keydown',e=>{
 if(ready(root)&&e.key==='Escape'&&state.panel){dismiss();draw()}
});
Object.assign(paths,{
 caution:'M12 3 2 20h20L12 3ZM12 9v4m0 3v.2',
 deny:'M8 2h8l6 6v8l-6 6H8l-6-6V8ZM9 9l6 6m0-6-6 6',
 unknown:'M12 22a10 10 0 1 1 0-20 10 10 0 1 1 0 20ZM12 11v5m0-9v.3'
});
run(root,()=>update('init',tabs[0]));
