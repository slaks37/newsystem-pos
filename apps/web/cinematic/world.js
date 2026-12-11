import * as T from 'three';
import { createModels, industries } from './models.js';

export const scenes = ['beginning','starter','builder','grower','scaler','expander','academy','investment','purpose','future'];

const shots = [
  { at: [0,.54,.48], delta: [7.0,5.3,9.1] },
  { at: [0,.63,.02], delta: [5.4,6.7,7.1] },
  { at: [.1,1.0,.12], delta: [7.35,7.9,9.55] },
  { at: [1.0,.5,1.05], delta: [8.7,6.8,9.9] },
  { at: [1.24,.57,.3], delta: [9.0,6.35,10.2] },
  { at: [-.85,.40,-1.34], delta: [14.6,13.7,18.4] },
  { at: [4.32,.75,-4.6], delta: [8.1,7.35,10.6] },
  { at: [-7.1,.65,-5.96], delta: [7.25,6.14,9.0] },
  { at: [-.38,.25,-2.12], delta: [15.7,13.3,18.4] },
  { at: [-.40,.36,.15], delta: [19.5,17.3,21.6] },
];

const clamp = (value, min = 0, max = 1) => Math.min(max, Math.max(min, value));
const mix = (from, to, t) => from + (to - from) * t;
const smooth = value => { const t = clamp(value); return t * t * (3 - 2 * t); };
const rise = (p, start, through) => smooth((p - start) / (through - start));
const at = (slot, axis) => shots[slot].at[axis];
const offset = (slot, axis) => shots[slot].delta[axis];
const sceneryColor = new T.Color(0xf1e7d5);
const groundAtDusk = new T.Color(0xc7b8a0);
const partnerColor = new T.Color(0xa39378);

export function createWorld(canvas, { high = true, onLost = () => {} } = {}) {
  const renderer = new T.WebGLRenderer({ canvas, antialias: high, powerPreference: 'default' });
  renderer.outputColorSpace = T.SRGBColorSpace;
  renderer.toneMapping = T.NeutralToneMapping;
  renderer.toneMappingExposure = 1.0;
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = T.PCFShadowMap;
  const scene = new T.Scene();
  scene.background = sceneryColor.clone();
  const camera = new T.PerspectiveCamera(31, 1, .16, 100);
  const m = createModels();
  const world = m.node(scene);
  const sky = new T.HemisphereLight(0xfff9ec,0x998b76,2.03);
  scene.add(sky);
  const sun = new T.DirectionalLight(0xfff1d6,3.2);
  sun.position.set(-10,16,8);
  sun.castShadow=true;
  Object.assign(sun.shadow.camera,{left:-22,right:22,top:21,bottom:-19,near:.6,far:54});
  sun.shadow.mapSize.set(high?1536:768,high?1536:768);
  sun.shadow.bias=-.00055;
  sun.shadow.normalBias=.028;
  sun.shadow.radius=2;
  scene.add(sun, sun.target);
  const fill=new T.DirectionalLight(0xe2edf6,.37);
  fill.position.set(5,9,-8);
  scene.add(fill);

  const floor=new T.Mesh(new T.PlaneGeometry(180,180),m.matte(0xe5d5b9));
  floor.rotation.x=-Math.PI/2;
  floor.position.y=-.342;
  floor.receiveShadow=true;
  scene.add(floor);
  const base=m.store(world,'food_beverage');
  const founder=m.person(world,0x456e55);
  founder.position.set(.71,.11,-1.09);
  founder.rotation.y=.55;
  const customer=m.person(world,0xc4883e,0xbd8563);
  const terrace=m.person(world,0x51798a,0x9c6545);
  terrace.position.set(-1.14,.07,2.24);
  terrace.rotation.y=-1.16;

  let interior, path, extension, outlets, academy, partnership, future;
  let simulationCount=0;
  const awards=new Map();
  let width=1,height=1,portrait=false,disposed=false;
  const lost=event=>{event.preventDefault();onLost();};
  canvas.addEventListener('webglcontextlost',lost);

  function reveal(group, amount, originY = 0) {
    group.visible=amount > .002;
    group.position.y=originY-(1-amount)*.18;
    group.scale.set(Math.max(.001,amount),Math.max(.001,amount),Math.max(.001,amount));
  }

  function lines(group, points, material=m.warm.gold) {
    for(let i=1;i<points.length;i++){
      const from=points[i-1], to=points[i];
      const length=Math.hypot(to[0]-from[0],to[1]-from[1]);
      const obj=m.box(group,length,.026,.070,material,(from[0]+to[0])/2,.015,(from[1]+to[1])/2);
      obj.rotation.y=-Math.atan2(to[1]-from[1],to[0]-from[0]);
    }
  }

  function buildInterior(){
    const g=m.node(world);
    const plates=[['KASIR',-.95,-.5],['STOK',-1.75,-1.67],['HPP',1.48,-.65]].map(([name,x,z])=>{
      const token=m.node(g,x,1.24,z);
      m.box(token,.87,.49,.055,m.warm.charcoal,0,0,0,.052);
      m.sign(token,name,'',0,0,.032,.80,.36,'#ffd88c','#26382e');
      return token;
    });
    const receipt=m.node(g,.02,.36,.21);
    m.box(receipt,.26,.008,.32,m.warm.light,0,0,0,.008);
    for(const z of [-.07,-.024,.04,.085]){
      m.box(receipt,.140,.010,.014,m.warm.charcoal,0,.004,z);
    }
    const achievement=m.badge(g, 'FIRST', 2.2,1.45,2.26);
    achievement.rotation.y=.15;
    return {g,plates,receipt,achievement};
  }

  function growthTrack() {
    const g=m.node(world);
    const points=[[-2.8,3.63],[-1.12,3.63],[.63,3.63],[2.45,3.63],[4.0,3.63]];
    lines(g,points);
    const tokens=points.map(([x,z],index)=>{
      const group=m.node(g,x,.05,z);
      m.tube(group,.19,.24,.12,m.warm.gold,0,.059,0,10);
      m.tube(group,.088,.088,.064,m.warm.amber,0,.147,0,16);
      if(index===3) m.badge(group,'HPP',0,.63,0).scale.setScalar(.54);
      return m.pack(group);
    });
    return {g,tokens};
  }

  function additionalOutlets(){
    const g=m.node(world);
    const roadbed=m.node(g);
    m.road(roadbed,-.5,4.56,19.7,1.68);
    m.road(roadbed,-3.52,-.61,1.58,11.91);
    m.road(roadbed,3.96,-2.92,15.16,1.32);
    lines(roadbed,[[-7.9,2.73],[-7.9,4.11],[3.9,4.11],[7.9,4.11],[7.9,2.52]]);
    lines(roadbed,[[-3.52,2.82],[-3.52,-2.24],[3.42,-2.24]]);
    const branches=[
      m.neighbor(g,'food_beverage',-7.8,.21,.08,.78),
      m.neighbor(g,'food_beverage',.30,-6.53,-.04,.73),
      m.neighbor(g,'food_beverage',7.7,-.08,-.10,.78),
    ];
    const token=m.badge(g, '4 TOKO',4.9,1.04,3.62);
    return {g,branches,roadbed,token};
  }

  function openingAcademy() {
    const g=m.node(world);
    const site=m.institution(g,'academy',6.28,-6.95);
    const books=m.node(g,6.55,1.1,-4.12);
    for(const [i,p] of [0x627966,0xd5aa52,0x9a6454].entries()){
      const cover=m.matte(p);
      const book=m.node(books,i*.40-.41,0,.16);
      book.rotation.y=(i-1)*-.18;
      m.box(book,.32,.53,.14,m.warm.light,0,.28,0,.025);
      m.box(book,.37,.57,.04,cover,0,.28,.09,.023);
      m.box(book,.37,.57,.04,cover,0,.28,-.09,.023);
      m.box(book,.042,.57,.195,cover,-.17,.28,0,.017);
    }
    m.pack(books);
    lines(g,[[3.94,-2.15],[6.28,-2.15],[6.28,-4.55]]);
    return {g,site,books};
  }

  function partnerCenter() {
    const g=m.node(world);
    m.institution(g,'partner',-7.53,-6.22);
    lines(g,[[-3.52,-3.85],[-7.53,-3.85],[-7.53,-4.02]]);
    const medal=m.badge(g,'SIAP',-5.42,1.0,-4.11);
    medal.rotation.y=.22;
    return {g,medal};
  }

  let framedBadge;
  const badgeCodes=['FIRST','30 HARI','LABA','RETENSI','TIM','100 JT','CABANG','4 TOKO','EKSPANSI','SIAP'];
  function chapterAward(code,p) {
    for(const award of awards.values())award.visible=false;
    if(!badgeCodes.includes(code)||p<2.3||['4 TOKO','SIAP'].includes(code))return;
    if(!awards.has(code))awards.set(code,m.badge(world,code,0,0,0));
    const award=awards.get(code);
    const late=p>5.7;
    award.visible=true;
    award.position.set(late?4.32:3.12,late?1.34:1.13,late?-2.95:3.5);
    award.rotation.y=.15;
    award.scale.setScalar(.78);
  }

  function finalTown() {
    const g=m.node(world);
    const stores=[
      m.neighbor(g,'retail',-7.65,8.06,.12,.66),
      m.neighbor(g,'laundry',-2.28,8.37,.05,.64),
      m.neighbor(g,'salon',2.72,8.32,-.05,.64),
      m.neighbor(g,'carwash',7.68,7.87,-.14,.66),
    ];
    for(let index=0;index<5;index++){
      const visitor=m.person(g,[0xb26956,0x39576c,0xb6a355,0x467151,0x704f45][index]);
      visitor.position.set(-8.1+index*3.91,.00,5.55-index%2*.25);
      visitor.rotation.y=.43+index*.15;
      visitor.scale.setScalar(.84);
    }
    return {g,stores};
  }

  // The simulator reuses complete building kits and shares the camera and lighting.
  const sandbox=m.node(scene);
  sandbox.visible=false;
  const demos=new Map();
  function distantStores(group,sector) {
    const kit=industries[sector];
    const body=m.matte(kit.walls);
    const trim=m.matte(kit.accent);
    const shadow=m.matte(kit.dark);
    return Array.from({length:14},(_,index)=>{
      const col=index%5, row=Math.floor(index/5);
      const block=m.node(group,(col-2)*3.4,.02,-7.9-row*2.85);
      m.box(block,2.43,.11,1.93,m.warm.light,0,.05,0);
      m.box(block,2.15,1.28,1.41,body,0,.74,0);
      m.box(block,2.31,.16,1.57,trim,0,1.47,0);
      m.box(block,.49,.78,.056,shadow,.48,.46,.72);
      m.box(block,.88,.41,.08,shadow,-.41,.81,.72);
      m.box(block,1.83,.23,.17,trim,0,1.11,.77);
      return m.pack(block);
    });
  }

  function simulation(scenario,preset) {
    const sector=Object.hasOwn(industries,scenario.sector)?scenario.sector:'food_beverage';
    const total=clamp(Math.round(scenario.outlets),1,20);
    simulationCount=total;
    let model=demos.get(sector);
    if(!model){
      const group=m.node(sandbox);
      const shop=m.store(group,sector,true);
      const street=m.road(group,0,3.69,19.4,1.37);
      const extras=[[-5.65,.12],[5.65,.10],[-5.65,-5.0],[0,-5.0],[5.65,-5.0]].map(([x,z])=>m.neighbor(group,sector,x,z,0,.72));
      const bar=m.node(group,2.03,0,1.34);
      const progress=m.box(bar,.31,1.6,.39,m.warm.amber,.03,.80,0,.035);
      const origin=m.box(bar,.31,.93,.39,m.warm.indigo,-.42,.465,0,.035);
      model={group,shop,street,extras,progress,origin,distant:null};
      demos.set(sector,model);
    }
    for(const [name,item] of demos) item.group.visible=name===sector;
    model.street.visible=total>1;
    model.extras.forEach((asset,index)=>{asset.visible=index+2<=total;});
    if(total>6&&!model.distant)model.distant=distantStores(model.group,sector);
    model.distant?.forEach((asset,index)=>{asset.visible=index+7<=total;});
    const ratio=scenario.growthRatio ?? 1;
    const height=clamp(.68+ratio*.29,.18,2.08);
    model.progress.scale.y=height;
    model.progress.position.y=height*.8;
    model.origin.visible=scenario.currentRevenue>0;
    const a=total>6?[0,.10,-5.5]:total>3?[0,.10,-.95]:[total===2?-1.55:0,.44,.50];
    const d=total>6?[15,19.0,21]:total>3?[12,11.8,16]:total>1?[10.9,7.2,13.7]:[7.1,5.2,9.3];
    setCamera(a,d,preset);
  }

  function setCamera(target,delta,preset) {
    const factor=(portrait?1.36:1)*(preset==='wide'?1.16:preset==='detail'?.88:1);
    const y=portrait?delta[1]*1.16:delta[1];
    camera.position.set(target[0]+delta[0]*factor,target[1]+y*factor,target[2]+delta[2]*factor);
    camera.lookAt(...target);
  }

  function frame(p, {camera:preset='natural',look='daylight',focus='world',transition='soft',scenario=null,selectedBadge=null,buildTime=p,badgePortrait=null} = {}) {
    if(disposed || width<2 || height<2) return;
    p=clamp(p,0,9);
    const built=clamp(buildTime,0,9);
    simulationCount=0;
    sandbox.visible=!!scenario;
    world.visible=!scenario&&!badgePortrait;
    if(framedBadge)framedBadge.visible=false;
    const dusk=scenario?0:look==='dusk'? .70 : rise(p,6.52,7.22)*(1-rise(p,7.52,8.25))*.84;
    scene.background.copy(sceneryColor).lerp(partnerColor,dusk);
    floor.material.color.set(0xe5d5b9).lerp(groundAtDusk,dusk);
    sun.intensity=mix(3.20,2.38,dusk);
    sky.intensity=mix(2.03,1.64,dusk);
    if(badgePortrait&&badgeCodes.includes(badgePortrait)){
      if(framedBadge)scene.remove(framedBadge);
      framedBadge=m.badge(scene,badgePortrait,0,.72,0);
      framedBadge.rotation.set(-.12,.23,-.08);
      setCamera([0,.74,0],[.03,.38,2.53],preset);
      renderer.render(scene,camera);
      return;
    }
    if(scenario){
      simulation(scenario,preset);
      renderer.render(scene,camera);
      return;
    }

    const index=Math.floor(p);
    const next=Math.min(9,index+1);
    const fraction=p-index;
    const t=transition==='steady'?fraction:transition==='hold'?smooth(smooth(fraction)):smooth(fraction);
    const point=[0,1,2].map(axis=>mix(at(index,axis),at(next,axis),t));
    const direction=[0,1,2].map(axis=>mix(offset(index,axis),offset(next,axis),t));
    if(focus==='equipment'&&p>.6&&p<3.4){
      point[1]+=.17;
      direction[0]*=.94;
      direction[2]*=.89;
    }
    setCamera(point,direction,preset);
    chapterAward(selectedBadge,p);
    const cut=rise(p,.40,.98)*(1-rise(p,3.43,4.11));
    const explode=rise(p,1.48,2.13)*(1-rise(p,2.63,3.15));
    base.face.position.y=-1.72*cut;
    base.face.scale.y=mix(1,.20,cut);
    base.face.visible=cut<.97;
    base.roof.position.set(-.37*cut,1.55*cut+explode*.75,-.44*cut-explode*.2);
    base.roof.scale.setScalar(1-.13*cut);
    base.roof.visible=cut<.92 || explode>.2;
    base.hinge.rotation.y=1.03*rise(p,.10,.55)*(1-rise(p,.89,1.19));
    founder.position.set(.6,.11,-.94+ .24*cut);
    customer.position.set(.18,.075,mix(3.06,.89,rise(p,.02,1.04)));
    customer.rotation.y=Math.PI-.22*cut;
    terrace.visible=p>1.9;
    if(p>.55&&p<3.67&&!interior) interior=buildInterior();
    if(interior){
      interior.g.visible=p>.52&&p<3.48;
      interior.plates.forEach((plate,i)=>{
        plate.visible=explode>.012;
        plate.position.y=1.12+explode*(.9+i*.32);
        plate.rotation.y=.16*explode;
        plate.scale.setScalar(mix(.58,1,explode));
      });
      reveal(interior.receipt,rise(p,.78,1.16)*(1-rise(p,1.52,1.88)),.80);
      const pin=rise(p,.73,1.08)*(1-rise(p,1.44,1.95));
      reveal(interior.achievement,focus==='milestone'?Math.max(.82,pin):pin,1.75);
    }
    if(p>2.22&&!path)path=growthTrack();
    if(path){
      path.g.visible=p>2.28;
      path.tokens.forEach((token,i)=>{
        reveal(token,rise(p,2.33+i*.106,2.68+i*.14),.06);
        if(selectedBadge===badgeCodes[i])token.scale.multiplyScalar(1.23);
      });
    }
    if(p>3.16&&!extension)extension=m.extension(world);
    if(extension)reveal(extension,rise(p,3.23,4.11),.03);
    if(p>4.11&&!outlets)outlets=additionalOutlets();
    if(outlets){
      outlets.g.visible=p>4.11;
      reveal(outlets.roadbed,rise(p,4.13,4.64));
      outlets.branches.forEach((branch,i)=>{
        const r=rise(p,4.20+i*.17,4.68+i*.18);
        branch.visible=r>.012;
        branch.position.y=-.32*(1-r);
        branch.scale.setScalar(.75*Math.max(.001,r));
      });
      reveal(outlets.token,rise(p,4.71,5.17)*(1-rise(p,5.58,6.38)),1.29);
    }
    if(built>5.16&&!academy)academy=openingAcademy();
    if(academy){
      academy.g.visible=built>5.16;
      reveal(academy.site,rise(built,5.18,6.03));
      reveal(academy.books,rise(p,5.64,6.06)*(1-rise(p,6.45,6.91)),1.05);
    }
    if(built>6.21&&!partnership)partnership=partnerCenter();
    if(partnership){
      reveal(partnership.g,rise(built,6.31,7.0));
      partnership.medal.visible=p<8.46;
    }
    if(built>8.12&&!future)future=finalTown();
    if(future){
      future.g.visible=built>8.13;
      future.stores.forEach((store,i)=>{
        const amount=rise(built,8.15+i*.078,8.64+i*.077);
        store.visible=amount>.002;
        store.scale.setScalar(Math.max(.001,.64*amount));
      });
    }
    renderer.render(scene,camera);
  }

  return {
    frame,
    setSize(w,h,ratio){
      width=w;height=h;
      portrait=h>w*1.06;
      camera.fov=portrait?40:31;
      camera.aspect=w/h;
      camera.updateProjectionMatrix();
      renderer.setPixelRatio(ratio);
      renderer.setSize(w,h,false);
    },
    info:()=>({
      drawCalls:renderer.info.render.calls,
      triangles:renderer.info.render.triangles,
      visible:simulationCount || [base.root.visible, ...(outlets?.branches??[]).map(branch=>branch.visible)].filter(Boolean).length,
      scene:scene.uuid,
    }),
    dispose(){
      if(disposed)return;
      disposed=true;
      canvas.removeEventListener('webglcontextlost',lost);
      const used=new Set();
      scene.traverse(child=>{if(child.geometry)used.add(child.geometry);});
      for(const item of used)item.dispose();
      m.dispose();
      renderer.dispose();
    },
  };
}
