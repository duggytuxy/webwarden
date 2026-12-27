// The signed extension comparison runs separately. These are local,
// non-navigable warning documents selected by the Rust controller.
const risks=['suspicious','malicious','disclosure'];
let expiryTimer;
function validProof(proof,host){
 const utc=/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/;
 return Boolean(proof&&host&&proof.subject===host&&proof.protocol==='TLSv1.3'&&
  proof.issuer==='WEBwarden Lab CA'&&typeof proof.sha256==='string'&&
  /^[0-9a-f]{64}$/.test(proof.sha256)&&utc.test(proof.valid_from)&&utc.test(proof.valid_to)&&
  Date.parse(proof.valid_from)<=Date.now()&&Date.now()<Date.parse(proof.valid_to)&&
  Date.parse(proof.valid_to)-Date.parse(proof.valid_from)===86400000);
}
function checkExpiry(){
 if(!policy?.proof||failed||root.inert||validProof(policy.proof,hosts[policy.site]))return;
 policy=Object.freeze({...policy,proof:null});
 draw(document.activeElement?.id);
}
function watchExpiry(view){
 clearTimeout(expiryTimer);
 if(!view.proof)return;
 expiryTimer=setTimeout(checkExpiry,Math.max(1,Date.parse(view.proof.valid_to)-Date.now()+1));
}
document.addEventListener('visibilitychange',checkExpiry);
window.addEventListener('focus',checkExpiry);

function riskIcon(risk){
 const mark=icon(risk==='suspicious'?'caution':'deny');
 mark.classList.add(risk==='suspicious'?'amber':'red');
 return mark;
}
function statusKind(){
 if(policy.risk!=='none')return policy.risk==='suspicious'?'amber':'red';
 return validProof(policy.proof,hosts[policy.site])?'green':'neutral';
}
function indicator(){
 const kind=statusKind();
 const label=t('security')+' · '+t(policy.risk==='none'?kind:policy.risk);
 const mark=policy.risk==='none'?icon(kind==='green'?'lock':'unknown'):riskIcon(policy.risk);
 const button=btn('security',label,'indicator '+kind,()=>open('security','security'),mark);
 button.setAttribute('aria-expanded',String(state.panel==='security'));
 return button;
}
function securityDetails(){
 const host=hosts[policy.site],proof=policy.proof,kind=statusKind();
 const risk=policy.risk;
 const heading=el('div','summary '+kind,
   risk==='none'?icon(kind==='green'?'lock':'unknown'):riskIcon(risk),
   el('div','',el('b','',t(risk==='none'?kind:risk)),el('small','',host)));
 const parts=[heading];
 if(risk!=='none')parts.push(note(risk+'Rule'));
 if(!validProof(proof,host))return [...parts,note('noProof')];
 const field=(key,value)=>el('div','fact',el('small','',t(key)),el('b','',value));
 const date=value=>new Date(value).toLocaleString(state.lang?'fr-FR':'en-GB',{timeZone:'UTC'})+' UTC';
 parts.push(group(t('certificate'),el('div','facts',
   field('protocol',proof.protocol.replace('v',' ')),field('subject',proof.subject),
   field('issuer',proof.issuer),field('validFrom',date(proof.valid_from)),
   field('validTo',date(proof.valid_to)),field('fingerprint',proof.sha256))),
   note('localTLS'));
 return parts;
}
function previousSafe(){
 const tab=current();
 for(let i=tab.index-1;i>=0;i--){
  if(tab.history[i]<5)return travel(i-tab.index);
 }
 return navigate(-1);
}
function warningPage(){
 const risk=policy.risk;
 const card=el('article','warning '+statusKind(),
  el('div','warnMark',riskIcon(risk)),
  el('div','warnBrand','NETwarden · '+t('localAlert')),
  el('h1','',t(risk+'Title')),
  el('p','destination',hosts[policy.site]),
  el('p','reason',t(risk+'Info')),
  el('div','rule',icon('shield'),el('div','',el('small','',t('basis')),el('b','',t(risk+'Rule')))),
  el('div','actions',
   btn('returnSafe',t('returnSafe'),'primary',previousSafe,icon('back'),t('returnSafe')),
   btn('inspect',t('security'),'inspect',()=>open('security','inspect'),t('security'),icon('go'))));
 card.setAttribute('role','alert');
 return card;
}
