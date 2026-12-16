(() => {
  const el = (name, text, props = {}) => Object.assign(document.createElement(name), {textContent:text ?? ''}, props);
  const p = text => el('p',text);
  const btn = (text, onclick) => el('button',text,{type:'button',onclick});
  const line = (parent, text) => {
    const article = el('article');
    article.append(p(text));
    parent.append(article);
    return article;
  };
  const field = (parent,title,type='text',props={}) => {
    const label=el('label',title);
    const input=type==='select'?el('select'):el('input',null,{type});
    Object.assign(input,{required:true},props);
    label.append(input);
    parent.append(label);
    return input;
  };
  const pick = (parent,title,list) => {
    const select=field(parent,title,'select');
    select.add(new Option('Pilih…',''));
    for(const [id,name] of list) select.add(new Option(name,id));
    return select;
  };
  const money = n=>'Rp'+n.toLocaleString('id-ID');
  const day = t=>new Date((t+25200)*1000).toISOString().slice(0,10);
  const hour = t=>new Date((t+25200)*1000).toISOString().slice(11,16);
  const when = s=>day(s.starts)+' · '+hour(s.starts)+'–'+hour(s.ends)+' WIB';
  const uid=()=>crypto.randomUUID();
  async function request(path,token,body){
    const r=await fetch(path,{method:body?'POST':'GET',cache:'no-store',
      headers:{...(token?{Authorization:'Bearer '+token}:{}),...(body?{'Content-Type':'application/json'}:{})},
      body:body?JSON.stringify(body):undefined});
    const data=await r.json();
    if(!r.ok)throw Error(r.status>=500?'Layanan belum terhubung atau sibuk. Coba lagi nanti.':data.error?.message||data.message||'Periksa isian dan muat ulang.');
    return data;
  }
  const publicPath='/api/v1/public/booking';
  async function booking(root){
    const outlet=new URLSearchParams(location.search).get('outlet');
    if(!outlet)throw Error('Tautan tidak lengkap.');
    const slots=await request(publicPath+'?outlet='+encodeURIComponent(outlet));
    root.replaceChildren(el('small','NEW SYSTEM  /  BOOKING SALON'));
    if(!slots.length){root.append(p('Belum ada jadwal tersedia. Hubungi salon untuk pilihan waktu lain.'));return;}
    root.append(el('h1',slots[0].business),p(slots[0].outlet+' · Pilih waktu kunjungan'));
    const form=el('form');
    root.append(form);
    const slot=pick(form,'Jadwal',slots.map(s=>[s.id,when(s)+' · '+s.stylist+' · '+s.service]));
    const name=field(form,'Nama panggilan','text',{maxLength:50});
    const phone=field(form,'Nomor HP untuk booking','tel',{placeholder:'08…',maxLength:24});
    const consent=field(form,'Saya setuju menerima konfirmasi melalui WhatsApp','checkbox',{required:false});
    const submit=el('button','Ajukan booking'),status=el('output');
    form.append(submit,status);
    form.onsubmit=async e=>{
      e.preventDefault();
      submit.disabled=true;
      const num=phone.value.replace(/[\s()-]/g,'').replace(/^\+/,'').replace(/^0/,'62');
      try{
        if(!/^628\d{7,12}$/.test(num))throw Error('Periksa nomor HP Indonesia.');
        await request(publicPath,null,{id:slot.value,customer:name.value,phone:num,consent:consent.checked});
        form.replaceChildren(el('h2','Permintaan diterima'),p(slot.selectedOptions[0].text),p('Tunggu konfirmasi dari salon sebelum datang.'));
      }catch(err){status.textContent=err.message;submit.disabled=false;}
    };
  }
  const publicRoot=document.getElementById('booking');
  if(publicRoot){booking(publicRoot).catch(e=>publicRoot.textContent=e.message);return;}
  class Tools extends HTMLElement{
    #session;
    #pending=false;
    #day=day(Date.now()/1000);
    set session(value){this.#session=value;}
    connectedCallback(){
      this.classList.add('ops');
      const panel=el('details'),tabs=el('div',null,{className:'ops-tabs'}),content=el('div'),status=el('output');
      this.replaceChildren(panel);
      const salon=this.dataset.salon==='true';
      const names=[...(salon?['Kalender']:[]),'DP & cicilan','Komisi','Resep'];
      panel.append(el('summary',salon?'Kalender salon & operasional':'Operasional usaha'),tabs,status,content);
      let active=names[0];
      const fetchOps=body=>request('/api/v1/operations',this.#session,body);
      const run=async body=>{
        if(this.#pending)return;
        this.#pending=true;
        status.textContent=body?'Menyimpan…':'Memuat…';
        let saved=false;
        try{
          if(body){await fetchOps(body);saved=true;}
          const data=await fetchOps();
          content.replaceChildren();
          for(const b of tabs.children)b.setAttribute('aria-pressed',String(b.textContent===active));
          this.render(content,active,data,run);
          status.textContent=saved?'Tersimpan.':'';
        }catch(err){status.textContent=saved?'Tersimpan. Muat ulang untuk melihat perubahan.':err.message;}
        finally{this.#pending=false;}
      };
      for(const n of names)tabs.append(btn(n,()=>{if(!this.#pending){active=n;run();}}));
      tabs.append(btn('Muat ulang',()=>run()));
      panel.ontoggle=()=>{if(panel.open)run();};
      const owner=this.closest('.owners');
      const online=owner.querySelector('[data-cloud]');
      online.onclick=async()=>{
        const box=online.closest('details'),out=box.querySelector('output');
        const question=box.querySelector('textarea').value.trim();
        if(!question){out.textContent='Isi pertanyaan dulu.';return;}
        const local=box.querySelector('[data-coach]');
        online.disabled=local.disabled=true;
        out.textContent='AI Coach sedang menyiapkan saran…';
        try{
          const summary=box.querySelector('input').checked?owner.querySelector('[data-summary]').textContent:'';
          const result=await fetchOps({action:'coach',question,summary});
          out.textContent='AI Coach online · Periksa sebelum diterapkan.\n'+result.answer;
        }catch(e){out.textContent=e.message+' Coba model lokal atau salin pertanyaan.';}
        finally{online.disabled=local.disabled=false;}
      };
    }
    render(root,active,data,run){
      const form=el('form');
      root.append(form);
      const save=(label,command)=>{
        form.append(el('button',label));
        form.onsubmit=e=>{e.preventDefault();run(command());};
      };
      if(active==='Kalender'){
        const link=location.origin+'/site/booking.html?outlet='+encodeURIComponent(this.dataset.outlet);
        form.append(el('a','Lihat halaman booking ↗',{href:link,target:'_blank',rel:'noopener'}),btn('Bagikan jadwal',async()=>{
          try{if(navigator.share)await navigator.share({url:link});else{await navigator.clipboard.writeText(link);alert('Tautan disalin.');}}catch(e){if(e.name!=='AbortError')prompt('Salin tautan',link);}
        }));
        const date=field(form,'Tanggal kalender · WIB','date',{value:this.#day});
        const list=el('section');
        root.append(list);
        const draw=()=>{
          this.#day=date.value;
          list.replaceChildren();
          const rows=data.slots.filter(s=>day(s.starts)===date.value);
          list.append(el('h2',rows.length+' jadwal · '+date.value));
          for(const s of rows){
            const row=line(list,hour(s.starts)+'–'+hour(s.ends)+' · '+s.stylist+' · '+s.service);
            row.append(p(({open:'Tersedia',requested:'Menunggu persetujuan',confirmed:'Dikonfirmasi'})[s.state]));
            if(s.customer)row.append(p(s.customer+' · '+s.phone));
            if(s.state==='requested')row.append(btn('Konfirmasi',()=>{
              if(confirm('Konfirmasi booking ini? Pesan WhatsApp dapat dibuka terpisah.'))run({action:'confirm',id:s.id});
            }));
            if(s.state==='confirmed' && s.consent && /^628\d{7,12}$/.test(s.phone)){
              const dateText=day(s.starts).split('-').reverse().join('/');
              const draft='Halo '+s.customer+', booking '+s.service+' dengan '+s.stylist+' sudah dikonfirmasi untuk '+dateText+' pukul '+hour(s.starts)+' WIB. Silakan balas pesan ini jika ingin mengubah jadwal. Terima kasih!';
              const details=el('details'), message=el('textarea',null,{value:draft,rows:5,maxLength:1000,className:'w-full border rounded-xl p-2'});
              message.setAttribute('aria-label','Pesan WhatsApp');
              const link=el('a','Buka WhatsApp ↗',{target:'_blank',rel:'noopener noreferrer',referrerPolicy:'no-referrer'});
              const sync=()=>{
                const text=message.value.trim();
                if(text)link.href='https://wa.me/'+s.phone+'?text='+encodeURIComponent(text);
                else link.removeAttribute('href');
              };
              message.oninput=sync;
              sync();
              details.append(el('summary','Pesan WhatsApp'),message,btn('Atur ulang pesan',()=>{message.value=draft;sync();}));
              row.append(details,link,p('Periksa pesan lalu tekan Kirim di WhatsApp.'));
            }
            row.append(btn('Batalkan',()=>{if(confirm('Batalkan jadwal? Beri tahu pelanggan secara manual.'))run({action:'cancel',id:s.id});}));
          }
        };
        date.onchange=draw;draw();
        const time=field(form,'Mulai','time'),minutes=field(form,'Durasi (menit)','number',{min:5,max:480,value:60});
        const stylist=field(form,'Stylist','text',{maxLength:64}),service=field(form,'Layanan','text',{maxLength:100});
        save('Buka slot booking',()=>({action:'slot',id:uid(),starts:Date.parse(date.value+'T'+time.value+':00+07:00')/1000,minutes:+minutes.value,stylist:stylist.value,service:service.value}));
      }
      if(active==='Komisi'){
        form.append(p('Dihitung per transaksi baru dari penjualan setelah diskon, sebelum pajak. Mengikuti akun kasir. Refund mengurangi total. Belum termasuk pembayaran komisi.'));
        const staff=pick(form,'Pegawai',data.staff.map(s=>[s.id,s.name]));
        const rate=field(form,'Komisi (%)','number',{min:0,max:100,step:0.01});
        staff.onchange=()=>rate.value=(data.staff.find(s=>s.id===staff.value)?.bps||0)/100;
        save('Simpan komisi',()=>({action:'rate',id:staff.value,bps:Math.round(rate.value*100)}));
        for(const s of data.staff)line(root,s.name+' · '+s.bps/100+'% · '+money(s.total)+' sejak diaktifkan');
        root.append(el('h2','Bagi komisi per struk'),p('Pilih struk dari 100 transaksi berkomisi terakhir. Pembagian bersifat final.'));
        if(!data.commissions.length)root.append(p('Belum ada transaksi dengan komisi.'));
        else{
          const select=pick(root,'Struk',data.commissions.map(c=>[c.id,c.receipt_number+' · '+money(c.amount)+' · '+c.name]));
          const group=el('form');
          root.append(group);
          select.onchange=()=>{
            group.replaceChildren();
            const sale=data.commissions.find(c=>c.id===select.value);
            if(!sale)return;
            if(sale.parts){
              for(const part of JSON.parse(sale.parts)){
                const name=data.staff.find(s=>s.id===part.staff)?.name||'Pegawai nonaktif';
                line(group,name+' · '+part.bps/100+'%');
              }
              return;
            }
            const inputs=data.staff.map(s=>[s,field(group,s.name+' (%)','number',{min:0,max:100,step:0.01,value:0})]);
            const preview=el('output'),submit=el('button','Tetapkan pembagian');
            const parts=()=>inputs.map(([s,n])=>({staff:s.id,bps:Math.round(n.value*100)})).filter(p=>p.bps>0);
            const validate=()=>{
              const rows=parts(),total=rows.reduce((a,b)=>a+b.bps,0);
              submit.disabled=total!==10000||rows.length<2||rows.length>20;
              preview.textContent='Total '+total/100+'% · Pilih 2–20 pegawai dengan total 100%.';
              if(submit.disabled)return;
              let sum=0,previous=0;
              preview.textContent=rows.map(row=>{
                sum+=row.bps;
                const next=Number((BigInt(sale.amount)*BigInt(sum)+5000n)/10000n);
                const amount=next-previous;previous=next;
                return data.staff.find(s=>s.id===row.staff).name+' · '+money(amount);
              }).join('\n');
            };
            group.oninput=validate;
            group.append(preview,submit);
            validate();
            group.onsubmit=e=>{
              e.preventDefault();
              if(!submit.disabled&&confirm('Tetapkan pembagian satu kali untuk '+sale.receipt_number+'?\n'+preview.textContent))run({action:'split',id:sale.id,parts:parts()});
            };
          };
        }
      }
      if(active==='Resep'){
        form.append(p('Buat menu racikan sebagai jasa dan bahan sebagai barang. Stok dan HPP dihitung saat transaksi tersinkron. Gunakan satuan bahan terkecil.'));
        const choices=type=>data.catalog.filter(p=>p.is_service===type).map(p=>[p.id,p.name+' ('+p.unit+')']);
        const menu=pick(form,'Menu / jasa',choices(1)),ingredient=pick(form,'Bahan',choices(0));
        const amount=field(form,'Jumlah bahan per satu menu','number',{min:0.001,step:0.001,max:100000});
        save('Simpan takaran',()=>({action:'recipe',menu:menu.value,ingredient:ingredient.value,milli:Math.round(amount.value*1000)}));
        const product=id=>data.catalog.find(p=>p.id===id);
        for(const r of data.recipes){
          const i=product(r.ingredient);
          line(root,(product(r.menu)?.name||'Menu lama')+' · '+r.milli/1000+' '+(i?.unit||'')+' '+(i?.name||'Bahan lama')).append(btn('Hapus',()=>{if(confirm('Hapus bahan dari resep?'))run({...r,action:'recipe',milli:0});}));
        }
      }
      if(active==='DP & cicilan'){
        form.append(p('Catat cicilan tunai atau transfer. Setelah lunas, pilih Pelunasan DP di Kasir dengan total yang sama. Jangan tagih lagi.'));
        const label=field(form,'Kode pesanan','text',{maxLength:100}),target=field(form,'Total tagihan (Rp)','number',{min:1,max:1e12});
        save('Buat tagihan',()=>({action:'deposit',id:uid(),label:label.value,target:+target.value}));
        for(const d of data.deposits){
          const row=line(root,d.label+' · '+money(d.paid)+' dari '+money(d.target));
          if(d.paid===d.target){
            const code='NS:'+d.id;
            row.append(p('Lunas · '+code),btn('Salin kode pelunasan',async()=>{try{await navigator.clipboard.writeText(code);alert('Kode disalin.');}catch{prompt('Salin kode',code);}}));
          }else{
            const pay=el('form');
            row.append(pay);
            const method=field(pay,'Cara bayar','select');
            method.add(new Option('Transfer','BANK'));
            method.add(new Option('Tunai','CASH'));
            const amount=field(pay,'Transfer masuk (Rp)','number',{min:1,max:d.target-d.paid});
            const ref=field(pay,'Referensi bank unik','text',{maxLength:90});
            const checked=field(pay,'Dana sudah masuk ke rekening','checkbox');
            const submit=el('button','Catat transfer');
            const hint=p('');
            pay.append(hint,submit);
            const key=uid();
            method.onchange=()=>{
              const cash=method.value==='CASH';
              amount.parentNode.firstChild.nodeValue=cash?'Tunai diterima (Rp)':'Transfer masuk (Rp)';
              ref.parentNode.hidden=ref.disabled=cash;
              checked.checked=false;
              checked.parentNode.firstChild.nodeValue=cash?'Uang sudah masuk ke laci':'Dana sudah masuk ke rekening';
              submit.textContent=cash?'Catat tunai':'Catat transfer';
              submit.disabled=cash&&!data.shift;
              hint.textContent=cash?(data.shift?'Masuk ke shift aktif Anda.':'Buka shift kasir Anda, lalu muat ulang.'):'';
            };
            pay.onsubmit=e=>{
              e.preventDefault();
              if(submit.disabled||!confirm('Catat '+money(+amount.value)+' untuk '+d.label+' ke jurnal?'))return;
              run({action:'pay',id:key,deposit:d.id,ref:ref.value,amount:+amount.value,method:method.value,shift:data.shift,verified:checked.checked});
            };
          }
        }
        if(data.history.length)root.append(el('h2','Riwayat cicilan'));
        for(const h of data.history)line(root,h.label+' · '+money(h.amount)+' · '+(h.method==='CASH'?'Tunai':'Transfer')+' · '+h.ref);
      }
    }
  }
  customElements.define('ns-tools',Tools);
  document.addEventListener('click',e=>{
    if(!e.target.closest('[data-thermal]'))return;
    const receipt=document.getElementById('newsystem-pos-printable-receipt');
    if(!receipt)return;
    if(!/Android/i.test(navigator.userAgent)){alert('Gunakan Android dengan aplikasi RawBT atau pilih Cetak.');return;}
    if(!confirm('Kirim struk ke aplikasi RawBT di Android? Pastikan printer thermal sudah dipasangkan.'))return;
    const text=receipt.innerText.normalize('NFKD').replace(/×/g,'x').replace(/[^\x20-\x7e\n]/g,' ').split('\n').flatMap(l=>l.match(/.{1,32}/g)||['']).join('\n');
    if(!globalThis.ReceiptPrinterEncoder){alert('SDK printer belum dimuat. Pilih Cetak atau muat ulang saat online.');return;}
    const printer=new ReceiptPrinterEncoder({language:'esc-pos',columns:32});
    printer.initialize();
    for(const line of text.split('\n'))printer.line(line);
    const bytes=printer.newline(3).encode();
    let binary='';
    for(const byte of bytes)binary+=String.fromCharCode(byte);
    const data=btoa(binary);
    location.href='intent:base64,'+data+'#Intent;scheme=rawbt;package=ru.a402d.rawbtprinter;end;';
  });
})();
