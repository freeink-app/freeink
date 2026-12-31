/* FreeInk website — no analytics, external runtime libraries or accounts. */

/** Where the files of the site are, also for the pages in vi/. */
const SITE = new URL('.', document.currentScript.src).href;

/** The layers of the app window in the language of the page. */
function loadPlates() {
  document.querySelectorAll('[data-plate]').forEach(img => {
    const src = `${SITE}assets/tour/${img.dataset.plate}-${document.documentElement.lang}.webp`;
    if (img.src !== src) img.src = src;
  });
}

(()=>{'use strict';
const storageKey = 'freeink-website-language';
const vi = document.documentElement.lang === 'vi';
const remember = lang => { try { localStorage.setItem(storageKey, lang); } catch {} };

/* Each language has its own pages. Links with ?lang=, as in the app, lead to the right one, and so
   does the last choice or the language of the browser. A Vietnamese page only gives way to ?lang=en:
   somebody may have found it with a search. */
const asked = new URLSearchParams(location.search).get('lang');
if (asked) remember(asked === 'vi' ? 'vi' : 'en');
let wanted = asked;
try { wanted ||= localStorage.getItem(storageKey); } catch {}
wanted ||= (navigator.language || '').startsWith('vi') ? 'vi' : 'en';
if (vi ? asked && asked !== 'vi' : wanted === 'vi') {
  location.replace(document.querySelector('.lang-btn:not(.is-active)').href + location.hash);
}
document.querySelectorAll('.lang-btn').forEach(link => link.addEventListener('click', () => {
  remember(link.lang);
  link.hash = location.hash; // the same place on the other page
}));

const menu = document.querySelector('.menu-toggle');
const links = document.getElementById('nav-content');
function setMenu(open) {
  links.classList.toggle('is-open', open);
  menu.setAttribute('aria-expanded', String(open));
  menu.setAttribute('aria-label', (vi ? ['Mở menu', 'Đóng menu'] : ['Open navigation', 'Close navigation'])[Number(open)]);
}
menu.addEventListener('click', () => setMenu(!links.classList.contains('is-open')));
document.addEventListener('click', event => {
  if (links.classList.contains('is-open') && !event.target.closest('.nav-shell')) setMenu(false);
});
links.querySelectorAll('a').forEach(link => link.addEventListener('click', () => setMenu(false)));
document.addEventListener('keydown', event => {
  if (event.key === 'Escape' && links.classList.contains('is-open')) {
    setMenu(false);
    menu.focus();
  }
});
const chapters = [...document.querySelectorAll('.contents a')].map(link => [link, document.getElementById(link.hash.slice(1))]);
function markChapter() {
  const now = chapters.findLast(([, part]) => part.getBoundingClientRect().top < innerHeight * .4) || chapters[0];
  chapters.forEach(([link]) => link === now[0] ? link.setAttribute('aria-current', 'true') : link.removeAttribute('aria-current'));
}
if (chapters.length) {
  addEventListener('scroll', markChapter, { passive: true });
  markChapter();
}
document.getElementById('year').textContent = String(new Date().getFullYear());
const releasePage='https://github.com/freeink-app/freeink/releases';
function setLink(id,url){const anchor=document.getElementById(id);if(anchor && /^https:\/\/github\.com\/freeink-app\/freeink\/releases(?:\/|$)/.test(url))anchor.href=url}
function assetUrl(asset){const value=asset?.browser_download_url;return typeof value==='string'&&/^https:\/\/github\.com\/freeink-app\/freeink\/releases\/download\//.test(value)?value:null}
async function loadLatestRelease(){try{const controller=new AbortController();const timeout=setTimeout(()=>controller.abort(),5500);let resp;try{resp=await fetch('https://api.github.com/repos/freeink-app/freeink/releases/latest',{signal:controller.signal,headers:{Accept:'application/vnd.github+json'}})}finally{clearTimeout(timeout)}if(!resp.ok)return;const latest=await resp.json();if(latest.draft||latest.prerelease||!/^v\d+\.\d+\.\d+$/.test(latest.tag_name)||!Array.isArray(latest.assets))return;const assets=latest.assets;const find=(regex)=>assets.find(a=>regex.test(a.name)&&assetUrl(a));const portable=find(/^FreeInk-\d+\.\d+\.\d+-rust-windows-x64\.exe$/),exe=find(/^FreeInk-\d+\.\d+\.\d+-setup\.exe$/)||portable,dmg=find(/^FreeInk-\d+\.\d+\.\d+-rust-macos-arm64\.dmg$/);setLink('hero-windows',exe?assetUrl(exe):releasePage);setLink('download-exe',exe?assetUrl(exe):releasePage);setLink('download-portable',portable?assetUrl(portable):releasePage);setLink('download-dmg',dmg?assetUrl(dmg):releasePage);document.querySelectorAll('.download-windows [data-version]').forEach(el=>el.textContent=latest.tag_name);document.querySelector('.download-mac [data-version]').textContent=dmg?latest.tag_name:vi?'Xem các bản phát hành':'See releases';if(!dmg)document.querySelector('#download-dmg span').textContent=vi?'Xem bản Mac':'Find Mac builds';}catch(error){/* Fallback links to the last verified assets remain usable. */}}
if (document.getElementById("download-exe")) loadLatestRelease();
})();
