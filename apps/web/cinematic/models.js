import * as T from 'three';
import { RoundedBoxGeometry } from 'three/addons/geometries/RoundedBoxGeometry.js';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

export const industries = {
  food_beverage: { sign: 'KOPI MULA', subtitle: 'KEDAI KOPI', accent: 0xefbb2d, dark: 0x26382e, walls: 0xf5e3bf },
  retail: { sign: 'TOKO RAPI', subtitle: 'KEBUTUHAN HARIAN', accent: 0x39705d, dark: 0x203c30, walls: 0xe9e6d3 },
  laundry: { sign: 'PUTAR', subtitle: 'LAUNDRY HARIAN', accent: 0x69a49e, dark: 0x24484d, walls: 0xe3ece3 },
  carwash: { sign: 'BILAS', subtitle: 'CARWASH & DETAILING', accent: 0xf1b536, dark: 0x293d49, walls: 0xd7ddd7 },
  salon: { sign: 'RAPI RAMBUT', subtitle: 'BARBERSHOP & SALON', accent: 0xad6359, dark: 0x3d3030, walls: 0xf2ddce },
};

export function createModels() {
  const materials = new Map();
  const geometry = new Map();
  const textures = new Map();
  const storefronts = new Map();

  function matte(color, options = {}) {
    const key = JSON.stringify([color, options]);
    if (!materials.has(key)) {
      materials.set(key, new T.MeshStandardMaterial({ color, roughness: 0.72, ...options }));
    }
    return materials.get(key);
  }

  const paper = matte(0xd9c3a0);
  const cement = matte(0xeadfcb);
  const light = matte(0xfff3dc);
  const charcoal = matte(0x262c2b);
  const gold = matte(0xc99836, { metalness: 0.53, roughness: 0.32 });
  const amber = matte(0xffbf3c, { emissive: 0xffba35, emissiveIntensity: 0.21 });
  const timber = matte(0x9e6541);
  const pane = matte(0x577875, { transparent: true, opacity: 0.51, roughness: 0.25, depthWrite: false });
  const steel = matte(0xb9c5bf, { metalness: 0.45, roughness: 0.25 });
  const leaf = matte(0x52724c);
  const leafLight = matte(0x799369);
  const china = matte(0xfff4e6, { roughness: 0.25 });
  const asphalt = matte(0x7d7b70);
  const darkBlue = matte(0x21384c, { roughness: 0.4 });
  const indigo = matte(0x5f7f91, { metalness: 0.28 });

  function mesh(parent, shape, material, x, y, z) {
    const obj = new T.Mesh(shape, material);
    obj.position.set(x, y, z);
    obj.castShadow = !material.transparent;
    obj.receiveShadow = !material.transparent;
    parent.add(obj);
    return obj;
  }

  function shape(key, make) {
    if (!geometry.has(key)) geometry.set(key, make());
    return geometry.get(key);
  }

  function box(parent, width, height, depth, mat, x, y, z, bevel = 0) {
    return mesh(parent, shape(['box', width, height, depth, bevel].join('/'), () => (
      bevel ? new RoundedBoxGeometry(width, height, depth, 2, bevel) : new T.BoxGeometry(width, height, depth)
    )), mat, x, y, z);
  }

  function tube(parent, top, bottom, height, mat, x, y, z, sides = 20) {
    return mesh(parent, shape(['tube', top, bottom, height, sides].join('/'),
      () => new T.CylinderGeometry(top, bottom, height, sides)), mat, x, y, z);
  }

  function node(parent, x = 0, y = 0, z = 0) {
    const group = new T.Group();
    group.position.set(x, y, z);
    parent.add(group);
    return group;
  }

  function pack(group) {
    group.updateMatrixWorld(true);
    const space = group.matrixWorld.clone().invert();
    const buckets = new Map();
    group.traverse(child => {
      if (!child.isMesh || child.isInstancedMesh || Array.isArray(child.material) || child.material.transparent) return;
      if (!buckets.has(child.material)) buckets.set(child.material, []);
      buckets.get(child.material).push(child);
    });
    for (const [material, meshes] of buckets) {
      if (meshes.length < 2) continue;
      const items = meshes.map(obj => {
        const geom = obj.geometry.index ? obj.geometry.toNonIndexed() : obj.geometry.clone();
        return geom.applyMatrix4(new T.Matrix4().multiplyMatrices(space, obj.matrixWorld));
      });
      const packed = mergeGeometries(items);
      items.forEach(item => item.dispose());
      if (!packed) continue;
      for (const original of meshes) original.removeFromParent();
      mesh(group, packed, material, 0, 0, 0);
    }
    return group;
  }

  function sign(parent, title, note, x, y, z, width, height, ink = '#f9e8c4', backdrop = '#26382e') {
    const key = [title, note, ink, backdrop].join('|');
    if (!textures.has(key)) {
      const canvas = document.createElement('canvas');
      canvas.width = 576;
      canvas.height = 168;
      const ctx = canvas.getContext('2d');
      ctx.fillStyle = backdrop;
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.strokeStyle = ink;
      ctx.globalAlpha = 0.55;
      ctx.lineWidth = 2;
      ctx.strokeRect(14, 14, 548, 140);
      ctx.globalAlpha = 1;
      ctx.fillStyle = ink;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.font = 'bold 61px Georgia';
      ctx.fillText(title, 288, note ? 70 : 84, 510);
      if (note) {
        ctx.font = '600 19px system-ui';
        ctx.letterSpacing = '3px';
        ctx.fillText(note, 288, 124, 510);
      }
      const texture = new T.CanvasTexture(canvas);
      texture.colorSpace = T.SRGBColorSpace;
      textures.set(key, { texture, material: new T.MeshStandardMaterial({ map: texture, roughness: 0.69 }) });
    }
    return mesh(parent, shape('sign/'+width+'/'+height, () => new T.PlaneGeometry(width, height)),
      textures.get(key).material, x, y, z);
  }

  function shrub(parent, x, y, z, full = true) {
    tube(parent, .18, .13, .25, matte(0xaa684b), x, y + .125, z);
    tube(parent, .026, .036, .44, timber, x, y + .39, z, 9);
    const crown = shape('plant', () => new T.IcosahedronGeometry(1, 1));
    for (const [dx,dy,dz,scale] of [[0,.66,0,.22],[-.12,.54,.06,.16],[.13,.54,-.03,.14],[.05,.76,.07,.12]]) {
      const top = mesh(parent, crown, dx > 0 ? leafLight : leaf, x+dx, y+dy, z+dz);
      top.scale.set(scale, full ? scale * 1.35 : scale, scale);
    }
  }

  function cup(parent, x, y, z) {
    tube(parent, .083, .066, .12, china, x, y + .06, z);
    tube(parent, .068, .068, .012, matte(0x5e382b), x, y + .124, z);
    const handle = mesh(parent, shape('cup-handle', () => new T.TorusGeometry(.043, .014, 8, 12)), china,
      x+.083,y+.067,z);
    handle.rotation.set(0, 0, .08);
  }

  function caféTable(parent, x, z) {
    const table = node(parent, x, 0, z);
    tube(table,.23,.24,.045,charcoal,0,.045,0);
    tube(table,.035,.052,.60,steel,0,.333,0);
    tube(table,.43,.43,.075,timber,0,.66,0);
    cup(table,-.12,.70,.1);
    cup(table,.16,.70,-.08);
    for (const offset of [-.67,.67]) {
      const chair = node(table,offset,0,.14);
      box(chair,.37,.065,.37,timber,0,.40,0,.025);
      box(chair,.05,.25,.35,timber,Math.sign(offset)*.17,.57,0);
      for(const [lx,lz] of [[-.14,-.14],[.14,-.14],[-.14,.14],[.14,.14]]) {
        box(chair,.031,.41,.031,charcoal,lx,.207,lz);
      }
    }
  }

  function rack(parent, x, z, colour = 0xb28d5d) {
    const shelf = node(parent,x,0,z);
    const wood = matte(colour);
    for (const side of [-.69,.69]) box(shelf,.060,1.85,.44,wood,side,.955,0);
    const items = [];
    for(let row=0;row<4;row++) {
      const y = row * .42 + .28;
      box(shelf,1.4,.05,.47,wood,0,y,0);
      for(let col=0;col<5;col++) items.push([col*.253-.51,y+.132,.02,(row+col*2)%4]);
    }
    for (const [index,color] of [0xd8af65,0x648d7d,0xe9d7b9,0xb76950].entries()){
      const subset=items.filter(item=>item[3]===index);
      const packet = new T.InstancedMesh(shape('parcel',()=>new T.BoxGeometry(.19,.208,.25)),matte(color),subset.length);
      const position = new T.Matrix4();
      subset.forEach(([xx,y,z],i)=>packet.setMatrixAt(i,position.makeTranslation(xx,y,z)));
      packet.castShadow=true;
      packet.receiveShadow=true;
      shelf.add(packet);
    }
    return shelf;
  }

  function till(parent, x, y, z) {
    const display = node(parent,x,y,z);
    box(display,.46,.055,.29,charcoal,0,.035,0,.024);
    box(display,.10,.17,.095,steel,0,.13,0);
    const screen = node(display,0,.39,.026);
    screen.rotation.x=-.20;
    box(screen,.58,.40,.060,charcoal,0,0,0,.035);
    sign(screen,'NS POS','KASIR TUNAI',0,0,.032,.53,.345,'#ffc800','#172c2b');
    box(display,.20,.11,.21,china,.40,.065,.035,.019);
    box(display,.12,.007,.20,light,.40,.19,.107);
    return display;
  }

  function coffeeSetup(parent) {
    const bar = node(parent,.87,0,-.69);
    box(bar,2.82,.88,.83,matte(0x51675a),0,.44,0,.025);
    for(let i=0;i<18;i++) box(bar,.035,.78,.025,timber,i*.151-1.28,.43,.426,.008);
    box(bar,2.91,.10,.93,light,0,.91,0,.028);
    till(bar,-.93,.96,.16);
    const machine = node(bar,.55,.99,0);
    box(machine,.74,.40,.46,steel,0,.21,0,.052);
    box(machine,.67,.20,.03,charcoal,0,.18,.24,.016);
    for (const xx of [-.19,.01,.20]){
      tube(machine,.039,.039,.20,gold,xx,.19,.27);
      cup(machine,xx,0,.29);
    }
    box(machine,.72,.052,.48,charcoal,0,.43,0,.018);
    rack(parent,-1.69,-1.52);
    caféTable(parent,-1.50,.74);
  }

  function washer(parent,x,z) {
    box(parent,.74,.92,.73,china,x,.46,z,.034);
    const inset = tube(parent,.275,.275,.019,steel,x,.41,z+.367);
    inset.rotation.x=Math.PI/2;
    const drum = tube(parent,.216,.216,.035,indigo,x,.41,z+.384);
    drum.rotation.x=Math.PI/2;
    box(parent,.43,.09,.022,charcoal,x-.01,.785,z+.366);
    tube(parent,.027,.027,.022,amber,x+.22,.785,z+.384).rotation.x=Math.PI/2;
  }

  function vehicle(parent,x,z){
    const car = node(parent,x,0,z);
    box(car,.94,.36,1.76,matte(0xce6048,{metalness:.28,roughness:.36}),0,.40,0,.13);
    box(car,.76,.33,.81,indigo,0,.67,-.10,.12);
    box(car,.93,.105,.085,steel,0,.24,.88,.025);
    for(const xx of [-.51,.51]) for(const zz of [-.55,.56]){
      const tire=tube(car,.228,.228,.123,charcoal,xx,.225,zz,24);
      tire.rotation.z=Math.PI/2;
      tube(car,.11,.11,.125,steel,xx*1.036,.225,zz,18).rotation.z=Math.PI/2;
    }
    for(const xx of [-.31,.31]) box(car,.18,.10,.06,china,xx,.43,.85,.014);
    return car;
  }

  function equipment(parent, sector) {
    switch (sector) {
      case 'food_beverage': coffeeSetup(parent); break;
      case 'retail':
        rack(parent,-1.4,-1.48);
        rack(parent,.10,-1.48);
        rack(parent,1.55,-1.48);
        box(parent,1.31,.85,.75,cement,1.34,.43,.77,.025);
        till(parent,1.34,.86,.85);
        box(parent,.42,.26,.4,matte(0xc79d40),-.9,.13,.7,.036);
        break;
      case 'laundry':
        [-1.52,-.67,.18,1.02].forEach(x=>washer(parent,x,-1.23));
        box(parent,1.41,.80,.60,cement,1.04,.40,.61,.035);
        till(parent,1.04,.82,.68);
        box(parent,.81,.43,.53,matte(0x9f7d55),-1.28,.215,.67,.036);
        for(const x of [-1.51,-1.02])box(parent,.22,.13,.35,light,x,.43,.67,.03);
        break;
      case 'carwash':
        box(parent,2.86,.035,2.46,asphalt,-.15,.03,-.04);
        vehicle(parent,-.18,-.12);
        for(const x of [-1.53,1.24]) box(parent,.085,1.78,.095,amber,x,.89,-.64,.023);
        box(parent,2.84,.095,.095,steel,-.145,1.80,-.64,.017);
        break;
      case 'salon':
        for(const x of [-1,.82]){
          box(parent,.72,1.00,.045,gold,x,1.44,-1.61,.035);
          box(parent,.65,.91,.045,indigo,x,1.44,-1.56,.032);
          box(parent,.94,.095,.46,timber,x,.89,-1.31,.025);
          tube(parent,.25,.26,.062,steel,x,.04,.04);
          tube(parent,.069,.081,.42,steel,x,.24,.04);
          box(parent,.51,.16,.52,charcoal,x,.49,.04,.044);
          box(parent,.52,.48,.13,charcoal,x,.76,-.19,.036);
          for(const offset of [-.32,.32])box(parent,.094,.095,.37,matte(0x895044),x+offset,.61,.04,.026);
        }
        till(parent,1.71,.77,.57);
        box(parent,.54,.75,.55,cement,1.71,.375,.57,.023);
        break;
    }
  }

  function store(parent,sector,showcase=false) {
    const kit = industries[sector];
    const root = node(parent);
    const ground = node(root);
    box(ground,6.85,.32,5.50,paper,0,-.17,.42,.12);
    box(ground,6.82,.075,5.46,cement,0,.024,.42,.07);
    box(ground,4.77,.071,3.71,matte(0xe5cba4),0,.07,-.15,.034);
    const wall = matte(kit.walls);
    const trim = matte(kit.dark);
    const paint = matte(kit.accent);
    const xSide=2.34, front=1.64, back=-1.90;
    box(ground,4.69,2.45,.175,wall,0,1.30,back,.034);
    for(const x of [-xSide,xSide])box(ground,.17,2.04,3.69,wall,x,1.10,-.15,.027);
    if(sector==='food_beverage'){
      caféTable(ground,-1.73,2.29);
      caféTable(ground,1.69,2.25);
    }
    shrub(ground,2.73,.07,1.95);
    shrub(ground,-2.79,.07,.64,false);
    for(let i=0;i<7;i++) box(ground,.86,.015,.040,matte(0xc6b69d),i*.87-2.61,.064,2.87);
    const interior = node(root,0,.10,0);
    equipment(interior,sector);
    const face = node(root);
    const roof = node(root);
    const hinge = node(face,-.54,.12,front+.04);
    const facadeHeight=2.16;
    for(const x of [-2.29,-.58,.58,2.29])box(face,.126,facadeHeight,.19,trim,x,1.18,front,.016);
    for(const x of [-1.44,1.44]){
      box(face,1.60,.075,.18,trim,x,.31,front,.017);
      box(face,1.59,1.43,.024,pane,x,1.06,front+.018);
      box(face,1.66,.08,.21,trim,x,1.81,front,.012);
      box(face,.049,1.43,.072,trim,x,1.06,front+.031);
    }
    box(hinge,1.05,1.93,.084,trim,.526,1.01,0,.020);
    box(hinge,.86,1.61,.019,pane,.526,1.03,.055,.015);
    box(hinge,.054,.26,.050,gold,.933,.93,.069,.016);
    box(face,4.76,.21,.26,wall,0,2.26,front,.029);
    const awning=node(face,0,1.98,front+.42);
    awning.rotation.x=.16;
    for(let i=0;i<14;i++){
      const x=(i-6.5)*.342;
      const cloth=i%2===0?paint:light;
      box(awning,.343,.052,.87,cloth,x,0,0,.012);
      box(awning,.343,.172,.058,cloth,x,-.06,.42,.025);
    }
    box(face,3.45,.57,.11,trim,0,2.36,front+.23,.036);
    sign(face,kit.sign,kit.subtitle,0,2.36,front+.295,3.26,.448);
    box(roof,4.95,.21,3.97,wall,0,2.55,-.14,.048);
    const roofEdge=matte(sector==='food_beverage'?0x475449:kit.dark);
    box(roof,4.96,.10,3.98,roofEdge,0,2.68,-.14,.054);
    for(const x of [-2.418,2.418])box(roof,.115,.20,3.91,paint,x,2.745,-.14,.019);
    box(roof,4.83,.18,.103,paint,0,2.745,1.80,.021);
    box(roof,1.14,.14,.97,steel,.94,2.785,-.75,.047);
    for(const x of [.6,.77,.96,1.13,1.33]) box(roof,.073,.028,.77,charcoal,x,2.873,-.75);
    if(showcase&&sector==='carwash') {
      face.position.y=1.52;
      face.scale.y=.39;
    }
    pack(ground);
    packFacade(face, hinge);
    pack(roof);
    pack(interior);
    return {root,ground,face,roof,interior,hinge};
  }

  // Keep the hinged door as a moveable part while packing the surrounding architecture.
  function packFacade(face,hinge){
    hinge.removeFromParent();
    const staticFace=node(face);
    const others=face.children.filter(child=>child!==staticFace);
    for(const child of others)staticFace.add(child);
    face.add(hinge);
    pack(staticFace);
    pack(hinge);
  }

  function person(parent, colour, skin=0xb57854) {
    const body=node(parent),shirt=matte(colour),tone=matte(skin);
    tube(body,.13,.105,.27,shirt,0,.72,0,12);
    tube(body,.115,.101,.18,tone,0,.963,.003,14);
    const scalp=mesh(body,shape('round-head',()=>new T.SphereGeometry(1,14,10)),charcoal,0,1.04,-.019);
    scalp.scale.set(.120,.095,.107);
    for(const side of [-1,1]){
      box(body,.095,.31,.09,matte(0x353c3b),side*.069,.34,0,.036);
      box(body,.12,.08,.19,charcoal,side*.069,.127,.045,.027);
      const arm=tube(body,.046,.037,.22,shirt,side*.159,.67,.017,11);
      arm.rotation.z=side*.18;
      tube(body,.035,.039,.122,tone,side*.17,.52,.030,10);
    }
    return pack(body);
  }

  function road(parent,x,z,width,depth) {
    const g=node(parent,x,0,z);
    box(g,width,.045,depth,asphalt,0,-.035,0,.038);
    const horizontal=width>depth;
    const length=horizontal?width:depth;
    const count=Math.floor(length/.74);
    const dashed=new T.InstancedMesh(shape(horizontal?'road-x':'road-z',
      ()=>new T.BoxGeometry(horizontal?.36:.055,.014,horizontal?.055:.36)), light,count);
    for(let i=0;i<count;i++) {
      const offset=i*.74-(count-1)*.37;
      dashed.setMatrixAt(i,new T.Matrix4().makeTranslation(horizontal?offset:0,0,horizontal?0:offset));
    }
    g.add(dashed);
    return g;
  }

  function neighbor(parent,sector,x,z,angle=0,scale=.76) {
    if(!storefronts.has(sector)){
      const template=store(new T.Group(),sector,true).root;
      template.removeFromParent();
      storefronts.set(sector,template);
    }
    const branch=storefronts.get(sector).clone();
    branch.position.set(x,0,z);
    branch.rotation.y=angle;
    branch.scale.setScalar(scale);
    parent.add(branch);
    return branch;
  }

  function extension(parent) {
    const g=node(parent,3.18,.03,-.11);
    box(g,2.76,.28,5.1,paper,0,-.19,.54,.09);
    box(g,2.69,.081,4.98,cement,0,-.012,.53,.035);
    box(g,2.14,2.38,.16,light,-.03,1.14,-1.66,.04);
    box(g,.212,1.82,3.23,light,1.17,.91,-.05,.03);
    box(g,2.28,.17,3.60,matte(0x586d5a),0,2.45,-.04,.056);
    box(g,2.18,.14,.16,amber,0,2.28,1.72,.033);
    caféTable(g,.04,.94);
    rack(g,.03,-1.47);
    shrub(g,1.11,0,2.36);
    return pack(g);
  }

  function institution(parent,kind,x,z) {
    const g=node(parent,x,0,z);
    const school=kind==='academy';
    const wall=school?matte(0xe9d8b4):matte(0x2b3235);
    const edge=school?matte(0xb7935d):gold;
    box(g,5.65,.28,4.84,paper,0,-.16,.36,.10);
    box(g,5.55,.086,4.75,cement,0,.022,.36,.06);
    box(g,4.18,2.76,3.52,wall,0,1.40,-.18,.05);
    box(g,4.54,.18,3.75,edge,0,2.89,-.18,.041);
    box(g,3.90,.10,3.21,matte(0x5b665d),0,3.02,-.18,.052);
    for(const x of [-1.76,-1.05,.0,1.05,1.76]){
      box(g,.18,2.48,.254,edge,x,1.28,1.69,.029);
      if(x!==0)box(g,.35,.91,.047,school?indigo:matte(0x3c6869),x+.29,1.74,1.599,.017);
    }
    box(g,3.85,.217,.27,edge,0,.42,1.77,.024);
    box(g,1.13,1.54,.045,pane,0,.99,1.634,.017);
    for(let step=0;step<3;step++)box(g,2.46,.09+step*.073,.32,cement,0,.055+step*.039,2.34-step*.29,.017);
    sign(g,school?'ACADEMY':'PARTNERSHIP',school?'BELAJAR BISNIS':'GROWTH CENTER',0,2.68,1.855,3.62,.42,
      school?'#f5e2ba':'#e9c36a',school?'#34564c':'#22292b');
    shrub(g,-2.39,0,1.20);
    shrub(g,2.34,0,1.22);
    return pack(g);
  }

  function badge(parent, code, x, y, z) {
    const g=node(parent,x,y,z);
    const rim=tube(g,.55,.55,.095,gold,0,0,0,6);
    rim.rotation.x=Math.PI/2;
    rim.rotation.y=Math.PI/6;
    const seal=tube(g,.46,.46,.10,matte(0x294438,{roughness:.43}),0,0,.018,6);
    seal.rotation.copy(rim.rotation);
    const ring=mesh(g,shape('medal-ring',()=>new T.TorusGeometry(.362,.019,9,32)),gold,0,0,.075);
    ring.castShadow=false;
    sign(g,code,'',0,0,.081,.52,.30,'#f7d07d','#294438');
    return pack(g);
  }

  return { matte, box, tube, node, road, store, extension, person, neighbor, institution,
    badge, sign, shrub, pack, warm:{cement,charcoal,amber,gold,light,indigo}, dispose() {
      geometry.forEach(obj=>obj.dispose());
      materials.forEach(obj=>obj.dispose());
      textures.forEach(({texture,material})=>{texture.dispose();material.dispose();});
    } };
}
