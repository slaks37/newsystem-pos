// Anonymous counters only. The queue leaves out URLs, user identifiers and simulator fields.
const sent = new Set();

export function trackJourney(event, detail = '') {
  if (navigator.globalPrivacyControl || navigator.doNotTrack === '1'
      || document.querySelector('[data-journey-preview="true"]')) return;
  const key = event + '/' + detail;
  if (sent.has(key)) return;
  sent.add(key);
  const body = JSON.stringify({event, detail});
  if (navigator.sendBeacon?.('/api/v1/public/journey-events', new Blob([body],{type:'application/json'}))) return;
  fetch('/api/v1/public/journey-events',{
    method:'POST', headers:{'Content-Type':'application/json'}, body,
    credentials:'same-origin', keepalive:true,
  }).catch(()=>{});
}
