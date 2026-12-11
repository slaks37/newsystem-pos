import { trackJourney } from './analytics.js';

const scenes = ['beginning','starter','builder','grower','scaler','expander','academy','investment','purpose','future'];
const preferenceKey = 'newsystem.reduced-motion.v1';
const planKey = 'newsystem.growth-plan.v1';
const query = matchMedia('(prefers-reduced-motion: reduce)');
const phone = matchMedia('(max-width: 700px)');
const loadWorld = () => import('./world.js');
const cap = (n,lo=0,hi=1)=>Math.max(lo,Math.min(hi,n));
const formatMoney = new Intl.NumberFormat('id-ID', {maximumFractionDigits:0});
const formatRatio = new Intl.NumberFormat('id-ID', {maximumFractionDigits:1});

let volatileReduced=false;
let adaptiveStatic=false;
function storedPreference(){
  if(location.pathname==='/studio/cinematic-preview')return volatileReduced;
  try{return localStorage.getItem(preferenceKey)==='1';}catch{return volatileReduced;}
}

function eligible(){
  const conn=navigator.connection;
  return !adaptiveStatic && !query.matches && !storedPreference() && !conn?.saveData
    && !['slow-2g','2g'].includes(conn?.effectiveType)
    && !(phone.matches && ((navigator.deviceMemory??8)<=4 || (navigator.hardwareConcurrency??8)<=3))
    && !!window.WebGL2RenderingContext;
}

function observe(element,callback, margin='0px'){
  if(!('IntersectionObserver' in window)){
    callback(true);
    return ()=>{};
  }
  const io=new IntersectionObserver(entries=>callback(entries[0].isIntersecting),{rootMargin:margin});
  io.observe(element);
  return ()=>io.disconnect();
}

function postPaint(initialize){
  const image=document.querySelector('.chapter-beginning img');
  const idle=()=>window.requestIdleCallback
    ? window.requestIdleCallback(initialize,{timeout:1000}) : window.setTimeout(initialize,130);
  if(image?.decode) image.decode().catch(()=>{}).then(idle);
  else idle();
}

function updateHeaderOffsets(root, signal){
  const nav=root.querySelector('.journey-navigation');
  const header=document.querySelector('.site-header');
  const measure=()=>{
    const height=Math.round(header?.getBoundingClientRect().height??0);
    root.style.setProperty('--public-header', height+'px');
    root.style.setProperty('--journey-top', (height+Math.round(nav.getBoundingClientRect().height))+'px');
  };
  if('ResizeObserver' in window){
    const observer=new ResizeObserver(measure);
    if(header)observer.observe(header);
    observer.observe(nav);
    signal.addEventListener('abort', () => observer.disconnect(), {once:true});
  }
  measure();
}

function createStory(root, signal) {
  const shell=root.querySelector('.journey-shell');
  const stage=root.querySelector('.world-stage');
  const canvas=root.querySelector('.world-canvas');
  const bar=root.querySelector('[data-journey-progress]');
  const counter=root.querySelector('[data-world-chapter]');
  const hud=root.querySelector('[data-world-title]');
  const hudValue=root.querySelector('[data-world-value]');
  const chapters=[...root.querySelectorAll('[data-chapter]')];
  const links=[...root.querySelectorAll('[data-chapter-link]')];
  const preview=root.dataset.journeyPreview==='true';
  const heights=chapters.map(chapter=>scenes.indexOf(chapter.dataset.chapter));
  const worldProgress=heights.map((_,i)=>Math.max(...heights.slice(0,i+1)));
  let renderer=null, initializing=false, painted=false, unavailable=false;
  let showing=false, near=false, queued=0, current=-1, ratio=1, width=0,height=0;
  let expensive=0,lastFrame=0,slowFrames=0,jumpUntil=0,jumpTimer=0;
  let measured=-1;

  function removeWorld(){
    renderer?.dispose();
    renderer=null;
    root.dataset.view='static';
  }

  function init(){
    if(signal.aborted || renderer || initializing || unavailable || !near || !eligible())return;
    initializing=true;
    loadWorld().then(({createWorld})=>{
      if(signal.aborted || !near || !eligible())return;
      renderer=createWorld(canvas,{
        high:!phone.matches && (navigator.deviceMemory??8)>4,
        onLost:()=>{unavailable=true;removeWorld();},
      });
      width=height=0;
      queue();
    }).catch(()=>{unavailable=true;removeWorld();}).finally(()=>{initializing=false;});
  }

  function step(){
    queued=0;
    const targetLine=innerHeight*(phone.matches ? .44 : .48);
    const positions=chapters.map(chapter=>{
      const box=chapter.getBoundingClientRect();
      return box.top+Math.min(130,box.height*.27);
    });
    let idx=0;
    while(idx+1<positions.length&&positions[idx+1]<=targetLine)idx++;
    const after=Math.min(idx+1,positions.length-1);
    const t=after===idx?0:cap((targetLine-positions[idx])/Math.max(1,positions[after]-positions[idx]));
    const chapter=chapters[idx];
    const start=heights[idx], end=heights[after];
    const sceneTime=Math.max(0,start+(end-start)*t);
    const buildTime=worldProgress[idx]+(worldProgress[after]-worldProgress[idx])*t;
    const elementIndex=Math.min(chapters.length-1,idx+(t>.56?1:0));
    if(elementIndex!==current){
      current=elementIndex;
      const active=chapters[current];
      const key=active.dataset.chapter;
      counter.textContent=active.dataset.number;
      hud.textContent=active.dataset.name;
      hudValue.textContent=active.querySelector('.chapter-metrics dd')?.textContent || '';
      root.dataset.activeChapter=key;
      for(const [i,link] of links.entries()){
        if(i===current){
          link.setAttribute('aria-current','location');
          const track=link.parentElement;
          const bounds=link.getBoundingClientRect(), slot=track.getBoundingClientRect();
          if(bounds.left<slot.left+2 || bounds.right>slot.right-2)track.scrollLeft+=bounds.left-slot.left-13;
        }else link.removeAttribute('aria-current');
      }
    }
    if(showing && current!==measured && !preview){
      measured=current;
      trackJourney(current===0?'first_chapter':'chapter_view',chapters[current].dataset.chapter);
    }
    bar.style.transform='scaleX('+cap((idx+t)/Math.max(1,chapters.length-1))+')';
    if(showing || preview) root.dataset.sceneProgress=sceneTime.toFixed(3);
    if(!renderer || !showing || document.hidden)return;
    if(painted && performance.now()<jumpUntil){
      clearTimeout(jumpTimer);
      jumpTimer=setTimeout(queue,Math.ceil(jumpUntil-performance.now()));
      return;
    }
    const area=stage.getBoundingClientRect();
    const w=Math.round(area.width),h=Math.round(area.height);
    const nextRatio=Math.min(devicePixelRatio||1,phone.matches?1:1.45,expensive>4?1:1.45);
    if(w!==width||h!==height||ratio!==nextRatio){
      width=w;height=h;ratio=nextRatio;
      renderer.setSize(w,h,ratio);
    }
    const started=performance.now();
    try{
      renderer.frame(sceneTime+(.004*(1-t)),{
        camera:chapter.dataset.camera, look:chapter.dataset.look, focus:chapter.dataset.focus,
        transition:chapter.dataset.transition, selectedBadge:chapter.dataset.badge, buildTime,
      });
      const duration=performance.now()-started;
      // The first shader compilation is a cold-start cost. Judge ongoing
      // rendering after the browser has already presented the first frame.
      if (painted) slowFrames=duration>120 ? slowFrames+1 : 0;
      if (phone.matches && slowFrames>=2) {
        adaptiveStatic=true;
        root.dataset.staticReason='performance';
        root.dispatchEvent(new Event('journey-quality-change'));
        removeWorld();
        return;
      }
      const info=renderer.info();
      stage.dataset.outletModels=String(info.visible);
      stage.dataset.triangles=String(info.triangles);
      stage.dataset.world=info.scene;
      if(!painted){
        painted=true;
        queue();
      }
      root.dataset.view='live';
    }catch{
      unavailable=true;
      removeWorld();
    }
    const spent=performance.now()-started;
    if(lastFrame && started-lastFrame<150 && spent>25)expensive++;
    lastFrame=started;
  }

  function queue(){
    if(!queued)queued=requestAnimationFrame(step);
  }

  for(const link of links)link.addEventListener('click',()=>{
    // Let the browser finish the link interaction and move the text first.
    jumpUntil=performance.now()+145;
  },{signal});
  addEventListener('scroll',queue,{passive:true,signal});
  addEventListener('resize',queue,{passive:true,signal});
  const visibleCleanup=observe(shell,visible=>{showing=visible;queue();});
  const nearCleanup=observe(shell,visible=>{near=visible;if(near)postPaint(init);},'280px');
  document.addEventListener('visibilitychange',()=>{if(!document.hidden)queue();},{signal});
  const pause=()=>{
    removeWorld();
    clearTimeout(jumpTimer);
    if(queued)cancelAnimationFrame(queued);
    queued=0;
  };
  addEventListener('pagehide',pause,{signal});
  addEventListener('pageshow',()=>postPaint(init),{signal});
  signal.addEventListener('abort',()=>{
    pause();
    nearCleanup();
    visibleCleanup();
  },{once:true});
  return ()=>{
    if(!eligible()){
      removeWorld();
    }else postPaint(init);
    queue();
  };
}

const objectives={
  revenue:['Catat omzet bulanan dan tentukan target penjualan harian.','Kalkulator target harian','/tools/kalkulator-target-harian'],
  profit:['Periksa HPP produk dan biaya rutin sebelum menetapkan target laba.','Kalkulator HPP','/tools/kalkulator-hpp'],
  operations:['Mulai dengan cek stok dan catat selisih secara berkala.','Panduan stok','/features/inventory'],
  team:['Tentukan peran, tulis panduan kerja, dan pilih materi pelatihan untuk staf.','Business Academy','/learn'],
  expansion:['Uji kecukupan kas, kesiapan tim, dan perkiraan biaya outlet tambahan.','Kalkulator ekspansi','/tools/kalkulator-ekspansi'],
  partnership:['Rapikan bukti transaksi, catatan biaya, dan tujuan kerja sama.','Panduan kemitraan','/partnership'],
};
const industryLinks={
  food_beverage:'/solutions/restoran',retail:'/solutions/retail',minimarket:'/solutions/minimarket',laundry:'/solutions/laundry',
  carwash:'/solutions/carwash',salon:'/solutions/barbershop',
};

function createSimulator(root, signal) {
  const form=root.querySelector('#journey-simulator-form');
  if(!form)return ()=>{};
  for(const control of form.querySelectorAll('input,select'))control.disabled=false;
  const wrap=root.querySelector('.simulator-visual');
  const image=wrap.querySelector('img');
  const markers=wrap.querySelector('[data-simulator-branches]');
  const message=root.querySelector('#simulator-message');
  const button=root.querySelector('[data-plan-submit]');
  const fallback=root.querySelector('[data-plan-fallback]');
  const preview=root.dataset.journeyPreview==='true';
  const results=Object.fromEntries([...root.querySelectorAll('[data-result]')].map(el=>[el.dataset.result,el]));
  let renderer=null,canvas=null,vis=false,loading=false,stop=false,state=null,started=false,frame=0;

  function read(){
    const fields=new FormData(form);
    const number=(name,min,max)=>{
      const raw=String(fields.get(name)??'');
      if(!/^\d+$/.test(raw))return null;
      const val=Number(raw);
      return Number.isSafeInteger(val) && val>=min && val<=max?val:null;
    };
    const sector=String(fields.get('sector')??'');
    const objective=String(fields.get('objective')??'');
    const revenue=number('revenue',0,1000000000000),targetRevenue=number('targetRevenue',1,1000000000000);
    const outlets=number('outlets',1,20),targetOutlets=number('targetOutlets',1,20);
    if(!Object.hasOwn(industryLinks,sector)||!Object.hasOwn(objectives,objective)
      ||[revenue,targetRevenue,outlets,targetOutlets].includes(null))return null;
    return {sector,objective,revenue,targetRevenue,outlets,targetOutlets};
  }

  function render(){
    frame=0;
    if(signal.aborted || !vis || !state || document.hidden || !eligible())return;
    if(renderer){
      const {width,height}=wrap.getBoundingClientRect();
      try{
        renderer.setSize(width,height,Math.min(devicePixelRatio||1,1.25));
        renderer.frame(0,{scenario:{
          sector:state.sector==='minimarket'?'retail':state.sector,outlets:state.targetOutlets,
          growthRatio:state.revenue?state.targetRevenue/state.revenue:1,
          currentRevenue:state.revenue,
        }});
        image.hidden=true;
        wrap.dataset.live='true';
        wrap.dataset.outlets=String(renderer.info().visible);
      }catch{stop=true;remove();}
      return;
    }
    if(loading || stop)return;
    loading=true;
    loadWorld().then(({createWorld})=>{
      if(signal.aborted || !vis || !eligible())return;
      canvas=document.createElement('canvas');
      canvas.setAttribute('aria-hidden','true');
      wrap.append(canvas);
      renderer=createWorld(canvas,{ high:false,onLost:()=>{stop=true;remove();} });
      queue();
    }).catch(()=>{stop=true;remove();}).finally(()=>{loading=false;});
  }

  function remove(){
    renderer?.dispose();
    renderer=null;
    canvas?.remove();
    canvas=null;
    delete wrap.dataset.live;
    delete wrap.dataset.outlets;
    image.hidden=false;
  }

  function queue(){
    if(!frame)frame=requestAnimationFrame(render);
  }

  function update(){
    state=read();
    if(!state){
      message.textContent='Isi omzet dan jumlah outlet dengan angka dalam rentang yang tersedia.';
      button.disabled=true;
      return;
    }
    button.disabled=false;
    message.textContent='';
    const {revenue,targetRevenue,outlets,targetOutlets,sector,objective}=state;
    results.revenue.textContent='Rp'+formatMoney.format(revenue);
    results.targetRevenue.textContent='Rp'+formatMoney.format(targetRevenue);
    const relative=revenue?100*(targetRevenue-revenue)/revenue:null;
    results.growth.textContent=relative===null?'Omzet awal Rp0':(relative>0?'+':'')+formatRatio.format(relative)+'%';
    results.outlets.textContent=outlets+' → '+targetOutlets;
    const milestone=targetOutlets>=4?'Multi-Outlet':targetOutlets>outlets?'Second Store'
      :targetRevenue>=100000000?'100 Million Club'
      :{profit:'Profit Master',team:'Team Builder',partnership:'Investment Ready'}[objective]||'30 Days Strong';
    results.milestone.textContent='Pencapaian yang dituju · '+milestone;
    results.next.textContent=objectives[objective][0];
    results.learn.textContent=objectives[objective][1];
    results.learn.href=objectives[objective][2];
    if(wrap.dataset.sector!==sector){
      image.src='/site/journey/'+(sector==='minimarket'?'retail':sector)+'-wide.webp';
      wrap.dataset.sector=sector;
    }
    markers.replaceChildren(...Array.from({length:targetOutlets},()=>document.createElement('i')));
    markers.hidden=false;
    queue();
  }

  form.addEventListener('input',event=>{
    if(!started && !preview){started=true;trackJourney('simulator_started');}
    if(event.target.name==='sector' && !preview && Object.hasOwn(industryLinks,event.target.value)) {
      trackJourney('industry_selected',event.target.value);
    }
    update();
  });
  form.addEventListener('submit',event=>{
    event.preventDefault();
    const plan=read();
    if(!plan || preview)return;
    try{
      localStorage.setItem(planKey,JSON.stringify({
        version:1, id:crypto.randomUUID(), sector:plan.sector, objective:plan.objective, current_revenue:plan.revenue,
        target_revenue:plan.targetRevenue, current_outlets:plan.outlets, target_outlets:plan.targetOutlets,
      }));
    }catch{
      message.textContent='Penyimpanan perangkat tidak tersedia. Kamu tetap bisa membuat target setelah masuk.';
      fallback.hidden=false;
      return;
    }
    trackJourney('simulator_completed');
    location.assign('/app/growth?perjalanan=1');
  });
  if(!preview){button.hidden=false;fallback.hidden=true;}
  const cleanup=observe(wrap,visible=>{vis=visible;if(vis)queue();});
  const resize='ResizeObserver' in window ? new ResizeObserver(queue) : null;
  resize?.observe(wrap);
  const pause=()=>{
    remove();
    if(frame)cancelAnimationFrame(frame);
    frame=0;
  };
  addEventListener('pagehide',pause,{signal});
  addEventListener('pageshow',queue,{signal});
  signal.addEventListener('abort',()=>{pause();cleanup();resize?.disconnect();},{once:true});
  update();
  return ()=>{ if(!eligible())remove();else queue(); };
}

export function mountJourney(root) {
  if(!root)return ()=>{};
  const controller=new AbortController();
  const {signal}=controller;
  const button=root.querySelector('[data-motion-switch]');
  root.dataset.view='static';
  updateHeaderOffsets(root,signal);
  const story=createStory(root,signal);
  const simulator=createSimulator(root,signal);
  if(root.dataset.journeyPreview!=='true')trackJourney('homepage_view');
  const motion=()=>{
    const reduced=query.matches||storedPreference();
    button.setAttribute('aria-pressed',String(reduced));
    root.dataset.motion=reduced?'reduced':'standard';
    story();
    simulator();
  };
  const updateMotion=()=>{
    volatileReduced=!storedPreference();
    if(root.dataset.journeyPreview!=='true'){
      try{localStorage.setItem(preferenceKey,volatileReduced?'1':'0');}
      catch{/* The page still respects the in-memory preference. */}
    }
    motion();
  };
  button.hidden=false;
  button.addEventListener('click',updateMotion,{signal});
  query.addEventListener('change',motion,{signal});
  phone.addEventListener('change',motion,{signal});
  root.addEventListener('journey-quality-change',simulator,{signal});
  motion();
  return ()=>controller.abort();
}

const root=document.querySelector('[data-cinematic]:not([data-journey-preview="true"])');
if(root)mountJourney(root);
