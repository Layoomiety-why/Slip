'use strict';
const $=s=>document.querySelector(s), main=$('main'), pop=$('#popup'), search=$('#search input');
const paths={
 home:'<path d="M3 10 12 2l9 8v10H15v-7H9v7H3Z"/>',
 search:'<circle cx="10" cy="10" r="7"/><path d="m15 15 6 6"/>',
 filter:'<path d="M3 6h18M7 12h10M10 18h4"/>',
 down:'<path d="m6 9 6 6 6-6" stroke="#999"/>',
 send:'<path fill="currentColor" stroke="none" d="M4 4 22 12 4 20v-6.5L17 12 4 10.5Z"/>',
 all:[2,14].map(x=>[2,14].map(y=>'<rect x="'+x+'" y="'+y+'" width="8" height="8" rx="1.5" fill="currentColor"/>').join('')).join(''),
 daily:'<path fill="currentColor" d="m11 5 2 6 6 2-6 2-2 6-2-6-6-2 6-2Z"/><path d="M19 1v6m-3-3h6M4 2v4M2 4h4"/>',
 random:'<g transform="rotate(-18 12 12)" fill="currentColor"><ellipse cx="7" cy="7" rx="2.3" ry="5"/><ellipse cx="16" cy="13" rx="2.3" ry="5"/><path d="M6 15h2m7 6h2"/></g>',
 trash:'<path d="M3 6h18M9 6V3h6v3m-10 0 1 15h12l1-15m-9 4v7m4-7v7"/>'
};
const icon=k=>'<svg viewBox="0 0 24 24" aria-hidden="true">'+paths[k]+'</svg>';
const esc=s=>String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;');
const pad=n=>String(n).padStart(2,'0');
function day(t){const d=new Date(t);return [d.getFullYear(),pad(d.getMonth()+1),pad(d.getDate())].join('-')}
function stamp(t){const d=new Date(t);return day(t)+' '+pad(d.getHours())+':'+pad(d.getMinutes())}
function ago(n){const d=new Date();d.setHours(0,0,0,0);d.setDate(d.getDate()-n);return +d}
const names={all:'全部笔记',daily:'每日回顾',random:'随机漫步',trash:'回收站'};
let db,data,tag='ego/ahamoments',view='tag',date='',period=0,onlyImages=false,editing=null,
  choices=[],selection=null,folded=new Set(),toastTimer,autoIndex=-1,reading=0;
function toast(msg){
  const t=$('#toast');t.textContent=msg;t.hidden=false;clearTimeout(toastTimer);
  toastTimer=setTimeout(()=>t.hidden=true,2400);
}
function persist(){
  if(!db){toast('当前仅在页面内保留，关闭后会丢失');return}
  try{
    const tx=db.transaction('state','readwrite');
    tx.onabort=()=>toast('本地保存失败，请先复制保留内容');
    tx.objectStore('state').put(data,'demo');
  }catch{toast('本地保存失败，请先复制保留内容')}
}
const md=window.markdownit({html:false,breaks:true});
const tagPattern=/(^|[\s，。！？、（(])#([\p{L}\p{N}_-]+(?:\/[\p{L}\p{N}_-]+)*)/gu;
function parse(text){
  const tags=new Set(),tokens=md.parse(text,{});
  for(const block of tokens){
    let link=false;
    for(const token of block.children||[]){
      if(token.type==='link_open')link=true;
      if(token.type==='link_close')link=false;
      if(!link&&token.type==='text'){
        for(const match of token.content.matchAll(tagPattern))tags.add(match[2]);
        token.content=esc(token.content).replace(tagPattern,'$1<button class="pill" data-tag="$2">#$2</button>');
        token.type='html_inline';
      }
    }
  }
  return {tags:[...tags],html:md.renderer.render(tokens,md.options,{})};
}
md.renderer.rules.image=(tokens,i)=>{
  const src=tokens[i].attrGet('src'),id=src.match(/^slip:([a-z0-9-]+)$/i)?.[1];
  return id&&Object.hasOwn(data.images,id)?'<img loading="lazy" alt="笔记图片" data-img="'+id+'" src="'+data.images[id]+'">':'[图片未加载]';
};
md.renderer.rules.link_open=(tokens,i)=>'<a target="_blank" rel="noopener noreferrer" href="'+esc(/^https?:\/\//i.test(tokens[i].attrGet('href'))?tokens[i].attrGet('href'):'about:blank')+'">';
const active=()=>data.notes.filter(n=>!n.deleted);
const has=(n,t)=>n.tags.some(k=>k===t||k.startsWith(t+'/'));
const get=id=>data.notes.find(n=>n.id===id);
function reindex(n){n.tags=parse(n.text).tags}
function tagList(){
  const tags=new Set();
  for(const n of active())for(const t of n.tags){
    const parts=t.split('/');
    for(let i=1;i<=parts.length;i++)tags.add(parts.slice(0,i).join('/'));
  }
  return [...tags].sort((a,b)=>a.localeCompare(b,'zh-CN'));
}
function sidebar(){
  const notes=active(),tags=tagList(),counts={};
  for(const n of notes)counts[day(n.time)]=(counts[day(n.time)]||0)+1;
  const days=notes.length?1+Math.round((ago(0)-new Date(Object.keys(counts).sort()[0]+'T00:00:00'))/86400000):0;
  $('#stats').innerHTML=[notes.length,tags.length,days].map((v,i)=>'<div><b>'+v+'</b>'+['笔记','标签','天'][i]+'</div>').join('');
  let squares='',months='',last=-1;
  for(let i=0;i<84;i++){
    const d=ago(83-i),s=day(d),m=new Date(d).getMonth(),c=counts[s]||0;
    squares+='<button data-day="'+s+'" class="'+(s===date||(!date&&i===83)?'current':'')+'" data-level="'+Math.min(c,3)+'" title="'+s+' · '+c+' 条笔记"></button>';
    if(i%7===0&&m!==last){
      months+='<span style="grid-column:'+(1+i/7)+'">'+('一 二 三 四 五 六 七 八 九 十 十一 十二'.split(' ')[m])+'月</span>';last=m;
    }
  }
  $('#calendar').innerHTML='<div class="weeks">'+squares+'</div><div class="months">'+months+'</div>';
  const nav=k=>'<button data-view="'+k+'" class="'+(view===k?'active':'')+'">'+icon(k)+names[k]+'</button>';
  $('#nav').innerHTML=['all','daily','random'].map(nav).join('');
  function row(t,pin=false){
    const kids=tags.filter(x=>x.startsWith(t+'/')&&x.split('/').length===t.split('/').length+1);
    const open=!folded.has(t),hasKids=kids.length&&!pin;
    return '<div class="row '+(tag===t?'active':'')+'" data-path="'+t+'">'+
      (hasKids?'<button class="fold '+(open?'':'closed')+'" data-fold="'+t+'" title="展开或折叠">'+(open?'⌄':'›')+'</button>':'')+
      '<button class="tagname" data-tag="'+t+'" title="右键管理标签"><b class="hash">#</b><span>'+(pin?t:t.split('/').at(-1))+'</span><small>'+notes.filter(n=>has(n,t)).length+'</small></button></div>'+
      (hasKids&&open?'<div class="kids">'+kids.map(k=>row(k)).join('')+'</div>':'');
  }
  $('#tree').innerHTML='<h3>置顶标签</h3>'+data.pins.filter(t=>tags.includes(t)).map(t=>row(t,true)).join('')+
    '<h3>全部标签</h3>'+tags.filter(t=>!t.includes('/')).map(t=>row(t)).join('')+'<nav style="margin-top:24px">'+nav('trash')+'</nav>';
}
function crumb(){
  let html='<button title="全部笔记" data-view="all">'+icon('home')+'</button>';
  if(tag){
    const parts=tag.split('/');
    html+=parts.map((k,i)=>'<i>/</i><button data-tag="'+parts.slice(0,i+1).join('/')+'">'+k+'</button>').join('')+
      '<button id="tagmenu" title="标签操作">'+icon('down')+'</button>';
  }else html+='<i>/</i>'+(date||names[view]);
  if(view==='random')html+='<button data-view="random">换一批</button>';
  $('#crumb').innerHTML=html;
}
function navigate(v,t='',d=''){
  if(reading)return toast('正在读取图片');
  view=v;tag=t;date=d;search.value='';period=0;onlyImages=false;editing=null;selection=null;
  $('#filters').hidden=true;filters();
  if(['random','daily'].includes(v)){
    const a=active().filter(n=>n.time<ago(0));
    if(v==='daily')a.sort((x,y)=>Math.sin(x.id*41+ago(0)/86400000)-Math.sin(y.id*41+ago(0)/86400000));
    else for(let i=a.length-1;i>0;i--){const j=Math.floor(Math.random()*(i+1));[a[i],a[j]]=[a[j],a[i]]}
    choices=a.slice(0,5).map(n=>n.id);
  }
  render();main.scrollTop=0;
}
function filters(){
  $('#filter').classList.toggle('on',!!(period||onlyImages));
  $('#filters').innerHTML=[[0,'全部时间'],[7,'近 7 天'],[30,'近 30 天'],[-1,'本周新增'],['img','含图片']].map(([k,label])=>
    '<button class="'+((k==='img'?onlyImages:period===k)?'on':'')+'" data-period="'+k+'">'+label+'</button>').join('');
}
function results(){
  const q=search.value.trim().toLowerCase(),days=period===-1?(new Date().getDay()+6)%7:period-1;
  let notes=data.notes.filter(n=>!!n.deleted===(view==='trash')&&(!tag||has(n,tag))&&(!date||day(n.time)===date)
    &&(!period||n.time>=ago(days))&&(!onlyImages||n.text.includes('](slip:'))&&n.text.toLowerCase().includes(q));
  if(['daily','random'].includes(view))return choices.map(id=>notes.find(n=>n.id===id)).filter(Boolean);
  return notes.sort((a,b)=>Number(!!b.pin)-Number(!!a.pin)||b.time-a.time);
}
const prefix=()=>tag?'#'+tag+'\n\n':'';
function editor(id){
  const key=id?'edit:'+id:'new:'+tag,initial=id?get(id).text:prefix();
  return '<div class="editor" data-key="'+key+'" data-id="'+id+'"><textarea aria-label="'+(id?'编辑笔记':'新建笔记')+'" placeholder="现在的想法是…" spellcheck="false">'+esc(data.drafts[key]??initial)+'</textarea><div class="photos"></div><div class="actions">'+
    (id?'<button data-cancel>取消</button>':'')+'<button class="send" title="保存 (Ctrl + Enter)">'+icon('send')+'</button></div></div>';
}
function resize(a){
  a.style.height='auto';a.style.height=(a.value===prefix()||!a.value?46:a.scrollHeight)+'px';
  a.classList.toggle('prefill',a.value===prefix());
  const photos=a.nextElementSibling;
  photos.innerHTML=[...a.value.matchAll(/!\[[^\]]*\]\(slip:([\w-]+)\)/g)].map(m=>{
    const id=m[1];if(!Object.hasOwn(data.images,id))return '';
    return '<span><img alt="预览" data-img="'+id+'" src="'+data.images[id]+'"><button data-remove="'+m.index+'" title="移除图片">×</button></span>';
  }).join('');
}
function render(){
  sidebar();crumb();
  $('#compose').innerHTML=['all','tag'].includes(view)?editor(0):'';
  const a=$('#compose textarea');if(a)resize(a);
  list();
}
function list(){
  const notes=results();
  $('#list').innerHTML=notes.map(n=>editing===n.id?editor(n.id):
    '<article data-note="'+n.id+'" class="'+(selection?.has(n.id)?'selected':'')+'"><div class="meta">'+
    (selection?'<input aria-label="选择笔记" type="checkbox" '+(selection.has(n.id)?'checked':'')+'>':'')+
    '<time>'+stamp(n.time)+'</time>'+(n.pin?'置顶':'')+(data.drafts['edit:'+n.id]!==undefined?'有草稿':'')+
    (n.deleted?'<button data-restore>恢复</button>':'<button class="more" title="更多操作">···</button>')+
    '</div><div class="content">'+parse(n.text).html+'</div></article>').join('')||
    '<div class="empty">'+(view==='trash'?'回收站是空的':'没有符合条件的笔记')+'</div>';
  const a=$('#list textarea');if(a)resize(a);
  batch();
}
function batch(){
  const b=$('#batch');b.hidden=!selection;
  if(selection)b.innerHTML='已选 '+selection.size+' 条<button data-batch="all">全选</button><button data-batch="copy">合并复制</button><button data-batch="exit">完成</button>';
}
function focusEnd(a){if(a){a.focus({preventScroll:true});a.setSelectionRange(a.value.length,a.value.length)}}
function edit(n){
  if(n.deleted||selection||reading)return;
  editing=n.id;list();const a=$('#list textarea');focusEnd(a);a.closest('.editor').scrollIntoView({block:'nearest'});
}
function cancel(){
  if(reading)return;
  const a=$('#list textarea');
  if(a&&a.value!==get(editing).text&&!confirm('放弃这次编辑？原笔记会保留。'))return;
  delete data.drafts['edit:'+editing];editing=null;persist();list();
}
function save(box){
  if(reading)return toast('正在读取图片');
  const a=box.querySelector('textarea'),text=a.value.trim(),id=Number(box.dataset.id);
  if(!text||(!id&&tag&&text===prefix().trim()))return toast('写点内容再保存');
  const note=id?get(id):{id:Date.now(),time:Date.now()};
  note.text=text;reindex(note);if(!id)data.notes.unshift(note);
  delete data.drafts[box.dataset.key];if(id)editing=null;
  persist();hide();render();
  if(!id){main.scrollTop=0;focusEnd($('#compose textarea'))}
  if(!results().includes(note))toast('已保存，当前筛选下不可见');
}
function hide(){pop.hidden=true;autoIndex=-1}
function menu(anchor,items,auto=false){
  pop.innerHTML='';pop.hidden=false;autoIndex=auto?0:-1;
  items.forEach(([label,fn,danger],i)=>{
    const b=document.createElement('button');b.textContent=label;
    if(danger)b.className='danger';
    if(auto&&i===0)b.className='chosen';
    b.onmousedown=e=>e.preventDefault();
    b.onclick=e=>{e.stopPropagation();hide();fn()};pop.append(b);
  });
  const r=anchor.getBoundingClientRect();
  pop.style.left=Math.max(6,Math.min(innerWidth-pop.offsetWidth-10,anchor.matches('.more')?r.right-pop.offsetWidth:r.left))+'px';
  pop.style.top=Math.max(5,r.bottom+pop.offsetHeight+8>innerHeight?r.top-pop.offsetHeight-5:r.bottom+5)+'px';
}
function draft(a){
  data.drafts[a.parentNode.dataset.key]=a.value;resize(a);persist();hide();
}
function insert(a,s,from=a.selectionStart,to=a.selectionEnd){
  a.setRangeText(s,from,to,'end');draft(a);a.focus();
}
document.addEventListener('input',e=>{
  const a=e.target;
  if(a===search){selection=null;list();main.scrollTop=0;return}
  if(a.tagName!=='TEXTAREA')return;
  draft(a);
  const end=a.selectionStart,m=a.value.slice(0,end).match(/(?:^|\s)#([\p{L}\p{N}_/-]*)$/u);
  if(!m)return;
  const items=tagList().filter(t=>t.toLowerCase().includes(m[1].toLowerCase())).slice(0,7);
  if(items.length)menu(a,items.map(t=>['#'+t,()=>insert(a,t+' ',end-m[1].length,end)]),true);
});
document.addEventListener('paste',async e=>{
  const a=e.target;if(a.tagName!=='TEXTAREA')return;
  const files=[...e.clipboardData.files].filter(f=>/^image\/(png|jpeg|gif|webp|bmp)$/i.test(f.type));
  if(!files.length)return;
  e.preventDefault();
  if(reading)return;
  reading++;a.readOnly=true;

  try{
    const imgs=await Promise.all(files.map(file=>new Promise((resolve,reject)=>{
      const reader=new FileReader();reader.onload=()=>resolve(reader.result);reader.onerror=reject;reader.readAsDataURL(file);
    })));
    const text=imgs.map(src=>{const id=crypto.randomUUID().slice(0,8);data.images[id]=src;return '![图片](slip:'+id+')'}).join('\n');
    insert(a,'\n'+text+'\n');
    if(!a.isConnected){render();toast('图片已保存在草稿中')}
  }catch{toast('图片读取失败，请重新粘贴')}finally{a.readOnly=false;reading--}
});
async function copy(text){
  try{await navigator.clipboard.writeText(text);toast('已复制')}catch{toast('浏览器未允许复制，请手动选择文字')}
}
function cardMenu(n,anchor){
  menu(anchor,[
    ['编辑',()=>edit(n)],['复制纯文本',()=>copy(anchor.closest('article').querySelector('.content').innerText)],
    ['复制 Markdown',()=>copy(n.text)], [n.pin?'取消置顶':'置顶',()=>{n.pin=!n.pin;persist();list()}],
    ['多选',()=>{selection=new Set([n.id]);list()}],
    ['删除',()=>{n.deleted=true;selection?.delete(n.id);persist();render();toast('已移至回收站')},true]
  ]);
}
function tagMenu(t,anchor){
  const pinned=data.pins.includes(t);
  menu(anchor,[[pinned?'取消置顶':'置顶标签',()=>{
    data.pins=pinned?data.pins.filter(k=>k!==t):[...data.pins,t];persist();sidebar();
  }],['多选笔记',()=>{if(tag!==t)navigate('tag',t);selection=new Set();list()}]]);
}
document.addEventListener('contextmenu',e=>{
  const row=e.target.closest('[data-path]');if(row){e.preventDefault();tagMenu(row.dataset.path,row)}
});
document.addEventListener('dblclick',e=>{
  const card=e.target.closest('article');if(card&&!e.target.closest('a,button,img,input'))edit(get(+card.dataset.note));
});
document.addEventListener('click',e=>{
  const el=e.target,b=el.closest('button'),card=el.closest('article');
  hide();
  if(el.closest('#viewer'))return $('#viewer').close();
  if(el.dataset.img){
    $('#viewer img').src=data.images[el.dataset.img];$('#viewer').showModal();return;
  }
  if(card&&selection&&!el.closest('a,.more')){
    const id=+card.dataset.note;
    if(selection.has(id))selection.delete(id);else selection.add(id);
    list();return;
  }
  if(!b)return;
  const d=b.dataset;
  if(d.view)return navigate(d.view);
  if(d.tag)return navigate('tag',d.tag);
  if(d.day)return date===d.day?navigate('all'):navigate('date','',d.day);
  if(d.fold){if(folded.has(d.fold))folded.delete(d.fold);else folded.add(d.fold);sidebar();return}
  if(b.id==='tagmenu')return tagMenu(tag,b);
  if(b.id==='filter'){$('#filters').hidden=!$('#filters').hidden;filters();return}
  if(d.period){
    if(d.period==='img')onlyImages=!onlyImages;else period=+d.period;
    selection=null;filters();list();return;
  }
  if(b.matches('.send'))return save(b.closest('.editor'));
  if(b.matches('[data-cancel]'))return cancel();
  if(d.remove){
    const a=b.closest('.editor').querySelector('textarea'),i=+d.remove;
    insert(a,'',i,a.value.indexOf(')',i)+1);return;
  }
  if(d.batch){
    if(d.batch==='copy')return selection.size?copy(results().filter(n=>selection.has(n.id)).map(n=>n.text).join('\n\n---\n\n')):toast('请先选择笔记');
    selection=d.batch==='all'?new Set(results().map(n=>n.id)):null;list();return;
  }
  if(card){
    const n=get(+card.dataset.note);
    if(b.matches('.more'))return cardMenu(n,b);
    if(b.matches('[data-restore]')){n.deleted=false;persist();render();toast('已恢复到全部笔记')}
  }
});
document.addEventListener('keydown',e=>{
  if(e.isComposing||$('#viewer').open)return;
  const a=e.target,key=e.key;
  if(e.ctrlKey&&key.toLowerCase()==='k'){e.preventDefault();hide();search.focus();search.select();return}
  if(key==='Escape'){
    if(!pop.hidden)return hide();
    if(a===search){search.value='';search.blur();list();return}
    if(selection){selection=null;list();return}
    if(editing)return cancel();
    $('#filters').hidden=true;return;
  }
  if(a.tagName!=='TEXTAREA')return;
  if(e.ctrlKey&&key==='Enter'){e.preventDefault();save(a.closest('.editor'));return}
  if(autoIndex>=0&&['Enter','Tab','ArrowDown','ArrowUp'].includes(key)){
    e.preventDefault();const rows=[...pop.children];
    if(key==='Enter'||key==='Tab')return rows[autoIndex].click();
    autoIndex=(autoIndex+(key==='ArrowDown'?1:-1)+rows.length)%rows.length;
    rows.forEach((r,i)=>r.classList.toggle('chosen',i===autoIndex));rows[autoIndex].scrollIntoView({block:'nearest'});
  }
});
for(const el of [main,$('aside')])el.addEventListener('scroll',hide);
window.addEventListener('resize',hide);
$('#search span').innerHTML=icon('search');$('#filter').innerHTML=icon('filter');
function start(saved){
  data=saved||demoData();data.notes.forEach(reindex);
  if(!saved&&db)persist();
  if(!active().some(n=>has(n,tag))){tag='';view='all'}
  render();focusEnd($('#compose textarea'));
}
try{
  const req=indexedDB.open('Slip-Prototype-Only',1);
  req.onupgradeneeded=()=>req.result.createObjectStore('state');
  req.onsuccess=()=>{
    db=req.result;
    const r=db.transaction('state').objectStore('state').get('demo');
    r.onsuccess=()=>start(r.result);
    r.onerror=()=>{db=null;start();toast('仅本次页面有效')};
  };
  req.onerror=()=>{start();toast('仅本次页面有效')};
}catch{start();toast('仅本次页面有效')}
