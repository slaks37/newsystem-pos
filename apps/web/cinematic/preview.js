import { mountJourney } from './journey.js';

let unmount = () => {};
addEventListener('message', ({origin, source, data}) => {
  if (window === parent || source !== parent || origin !== location.origin) return;
  const {pathname, hostname} = parent.location;
  const adminRoot = pathname === '/' && hostname === 'admin.newsystem.space';
  if (pathname !== '/admin' && !adminRoot) return;
  if (data?.type !== 'cinematic-preview' || typeof data.html !== 'string') return;
  const preview = new DOMParser().parseFromString(data.html, 'text/html');
  if (!preview.querySelector('[data-journey-preview="true"]')) return;
  preview.querySelectorAll('script,iframe,object,embed').forEach(element => element.remove());
  unmount();
  document.body.replaceChildren(...preview.body.childNodes);
  unmount = mountJourney(document.querySelector('[data-cinematic]'));
  parent.postMessage('cinematic-preview-ready', location.origin);
});

document.addEventListener('click', (event) => {
  const link = event.target.closest('a');
  if (link && !link.getAttribute('href').startsWith('#')) event.preventDefault();
});
document.addEventListener('submit', (event) => event.preventDefault());
