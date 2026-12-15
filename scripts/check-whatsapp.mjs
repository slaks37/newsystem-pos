// Read-only verification. Never echo tokens, phone numbers or raw Graph responses.
import {readFileSync} from 'node:fs';
import {strict as assert} from 'node:assert';
const template=JSON.parse(readFileSync(new URL('../infrastructure/whatsapp-booking.id.json',import.meta.url)));
const {NS_WA_PHONE_ID:phone,NS_WA_TOKEN:token,NS_WA_WABA_ID:waba,NS_WA_TEMPLATE:name}=process.env;
function matches(t){
  const body=t.components?.find(c=>c.type==='BODY');
  return t.status==='APPROVED' && t.name===name && t.language==='id' && t.category==='UTILITY'
    && body?.text===template.components[0].text
    && t.components.every(c=>c.type==='BODY'||c.type==='FOOTER');
}
async function graph(resource,fields){
 const query=new URLSearchParams({fields,limit:'100'});
 if(resource==='message_templates')query.set('name',name);
 const r=await fetch('https://graph.facebook.com/v27.0/'+waba+'/'+resource+'?'+query,{
   headers:{Authorization:'Bearer '+token},redirect:'error',signal:AbortSignal.timeout(15000)
 });
 if(!r.ok)throw Error('Meta HTTP '+r.status+'. Periksa izin dan akun.');
 return (await r.json()).data;
}
assert.deepEqual(template.components[0].text.match(/\{\{\d+\}\}/g),['{{1}}','{{2}}']);
if(process.argv.includes('--offline')){
 console.log('PASS draft template, id, service then appointment time. No remote check.');
}else if(!token || !name || !/^\d+$/.test(phone||'') || !/^\d+$/.test(waba||'')){
 console.error('Belum terhubung. Perlu NS_WA_WABA_ID, NS_WA_PHONE_ID, NS_WA_TOKEN, NS_WA_TEMPLATE.');
 process.exitCode=1;
}else{
 try{
  const numbers=await graph('phone_numbers','id,code_verification_status');
  if(!numbers.some(n=>n.id===phone&&n.code_verification_status==='VERIFIED'))throw Error('Pengirim terverifikasi belum ditemukan di akun ini.');
  const templates=await graph('message_templates','name,status,category,language,components');
  if(!templates.some(matches))throw Error('Template id yang disetujui dan sesuai draf belum ditemukan.');
  console.log('Pengirim terverifikasi dan template disetujui. Tidak ada pesan dikirim.');
 }catch(error){console.error(error.message);process.exitCode=1;}
}
