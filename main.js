/* FreeInk website — no analytics, external runtime libraries or accounts. */

/** The layers of the app window in the language of the page. */
function loadPlates() {
  document.querySelectorAll('[data-plate]').forEach(img => {
    const src = `assets/tour/${img.dataset.plate}-${document.documentElement.lang === 'vi' ? 'vi' : 'en'}.webp`;
    if (img.getAttribute('src') !== src) img.src = src;
  });
}

(()=>{'use strict';
const translations={
 en:{
  windowsWarning:'First time opening FreeInk? If Windows shows a blue warning, click More info, then Run anyway.',installHelp:'Step-by-step install guide →',navSupport:'Support',skip:'Skip to content',navFeatures:'Features',navDownload:'Get FreeInk',heroLine1:'Make room for',heroLine2:'every idea',heroDesc:'A free handwriting app for Windows and Mac. Annotate PDFs, add space for your answers, and edit Word files—all offline.',downloadWin:'Download for Windows',otherDownloads:'Download for Mac',heroNote:'Free forever · No account needed · No ads',trust1Title:'Free',trust1Desc:'No fees or subscriptions, ever.',trust2Title:'Works offline',trust2Desc:'Your notes stay on your computer.',trust3Title:'Always sharp',trust3Desc:'Zoom in or print without blurry ink.',featuresTitle:"What can you do|with FreeInk?",featuresDesc:"Pick a feature to see where it lives in the app and how it works.",feat1Title:"Write and highlight",feat1Body:"Press harder for thicker lines. Use the lasso to move a diagram or copy it to another note.",feat2Title:"Organize your pages",feat2Body:"Add pages, switch between ruled and graph paper, or sort and search your notes.",feat3Title:"Make space in a PDF",feat3Body:'Press Enter after a question. Everything below shifts down along with your handwriting.',feat4Title:"Edit Word files",feat4Body:'Type and write by hand right inside a Word file. It stays editable in Word.',feat5Title:'Keep your notes safe',feat5Body:'FreeInk backs up your notes every day. Add a USB drive for an extra copy.',feat6Title:'Share and print',feat6Body:'Export a note as a PDF or image to send. Preview every page before printing.',previewAlt:'FreeInk showing a physics note with ink, highlighter, shapes, and text on ruled paper',downloadTitle:'Get FreeInk',downloadDesc:'Pick your platform. No account required.',windowsDesc:'For Windows 10 and 11. Works with a mouse, drawing tablet, or pen display.',latest:'LATEST',windowsExe:'Download for Windows',windowsPortable:'Portable version (no install)',macDesc:'For Macs with Apple silicon (M1 or newer).',macDmg:'Download for Mac',macWarning:'Drag FreeInk to Applications. If macOS blocks it the first time, open System Settings → Privacy & Security and click Open Anyway.',allReleases:'All versions →',faqTitle:'Frequently asked questions',faq1Q:'Is FreeInk really free?',faq1A:'Yes. No payment, no subscription, and no account needed. FreeInk is open source, so anyone can inspect the code.',faq2Q:'Where are my notes saved?',faq2A:'Right on your computer. FreeInk saves automatically as you write and makes a daily backup. Want them on another computer too? Check the user guide.',faq3Q:'Does my handwriting get blurry in a PDF?',faq3A:'No. Your ink stays crisp no matter how far you zoom in, and so does the PDF text. Only photos and scanned pages keep their original resolution.',faq4Q:'Can I open PDF and Word files?',faq4A:'Yes—just drag them into the FreeInk window. You can write on PDFs by hand, and edit both text and ink in Word files.',faq5Q:'Why does my computer show a warning?',faq5A:'Windows and macOS warn about any app from a developer without a paid signing certificate, and FreeInk doesn’t have one yet. Continue only if you downloaded it from this site. See Support for what to click.',faq6Q:'How do I get updates?',faq6A:'Automatically. FreeInk downloads new versions in the background and installs them when you close the app. Your notes stay untouched.',moreQuestions:'Still need help?',readManual:'Visit Support',closingTitle:'Ready to|write?',closingDesc:'Download it, open it, and start writing.',closingButton:'Get FreeInk for free',footerDesc:'A free app for writing by hand.',footerSource:'Source code',footerManual:'User guide',footerLicense:'MIT license',footerIndependent:'Independent open-source project.',macUnavailable:'Find Mac builds',macVersionUnavailable:'See releases',pageDescription:'Write by hand, add space in PDFs, and edit Word files offline. FreeInk is a free, open-source notebook for Windows and Mac.'
 },
 vi:{
  windowsWarning:'Lần đầu mở, nếu Windows hiện cảnh báo màu xanh, bạn bấm More info (Thông tin thêm) rồi chọn Run anyway (Vẫn chạy).',installHelp:'Hướng dẫn cài đặt từng bước →',navSupport:'Hỗ trợ',skip:'Bỏ qua đến nội dung chính',navFeatures:'Tính năng',navDownload:'Tải FreeInk',heroLine1:'Ghi lại',heroLine2:'mọi ý tưởng',heroDesc:'Ứng dụng viết tay miễn phí cho Windows và Mac. Ghi chú lên PDF, chừa chỗ giải bài, sửa trực tiếp file Word—hoàn toàn không cần mạng.',downloadWin:'Tải cho Windows',otherDownloads:'Tải cho Mac',heroNote:'Miễn phí mãi mãi · Không cần tài khoản · Không quảng cáo',trust1Title:'Miễn phí',trust1Desc:'Không mất phí, không gói trả tiền.',trust2Title:'Dùng không cần mạng',trust2Desc:'Ghi chú được lưu ngay trên máy bạn.',trust3Title:'Luôn sắc nét',trust3Desc:'Phóng to hay in ra, nét chữ vẫn rõ.',featuresTitle:"Bạn có thể làm gì|với FreeInk?",featuresDesc:"Chọn một tính năng để xem vị trí trên giao diện và cách dùng.",feat1Title:"Viết và đánh dấu",feat1Body:"Nhấn bút mạnh hơn để nét đậm hơn. Dùng Khoanh chọn để di chuyển hình vẽ hoặc chép sang ghi chú khác.",feat2Title:"Sắp xếp trang ghi chú",feat2Body:"Thêm trang, đổi giấy kẻ ngang sang ô ly, hoặc sắp xếp và tìm ghi chú.",feat3Title:"Chừa chỗ trong PDF",feat3Body:'Bấm Enter sau câu hỏi. Toàn bộ phần bên dưới và nét viết sẽ tự dời xuống để bạn viết lời giải.',feat4Title:"Sửa file Word",feat4Body:'Vừa gõ chữ vừa viết tay ngay trong file Word. Mở lại bằng Microsoft Word vẫn sửa tiếp được.',feat5Title:'An tâm không mất bài',feat5Body:'FreeInk tự sao lưu mỗi ngày. Cắm thêm USB nếu bạn muốn giữ thêm một bản dự phòng.',feat6Title:'Chia sẻ và in ấn',feat6Body:'Xuất ghi chú thành PDF hoặc ảnh để gửi đi. Xem trước từng trang rồi mới in.',previewAlt:'FreeInk với một ghi chú môn Vật lý: nét bút, bút đánh dấu, hình vẽ và chữ gõ trên giấy kẻ ngang',downloadTitle:'Tải FreeInk',downloadDesc:'Chọn hệ điều hành bạn đang dùng. Không cần tạo tài khoản.',windowsDesc:'Cho Windows 10 và 11. Dùng tốt với chuột, bảng vẽ hoặc màn hình cảm ứng có bút.',latest:'MỚI NHẤT',windowsExe:'Tải cho Windows',windowsPortable:'Bản dùng ngay (không cần cài)',macDesc:'Cho máy Mac chạy chip Apple (M1 trở lên).',macDmg:'Tải cho Mac',macWarning:'Kéo FreeInk vào Applications (Ứng dụng). Nếu lần đầu mở bị macOS chặn, vào Cài đặt hệ thống → Quyền riêng tư & Bảo mật rồi bấm Vẫn mở (Open Anyway).',allReleases:'Tất cả phiên bản →',faqTitle:'Câu hỏi thường gặp',faq1Q:'FreeInk có miễn phí thật không?',faq1A:'Có. Không thu phí, không cần tạo tài khoản. FreeInk là mã nguồn mở nên ai cũng có thể xem cách ứng dụng hoạt động.',faq2Q:'Ghi chú của tôi được lưu ở đâu?',faq2A:'Ngay trên máy tính của bạn. FreeInk tự lưu trong lúc bạn viết và tự sao lưu mỗi ngày. Nếu muốn dùng trên nhiều máy, bạn xem cách bật trong Hướng dẫn sử dụng.',faq3Q:'Phóng to PDF thì nét viết có bị mờ không?',faq3A:'Không. Nét viết tay và chữ gốc của PDF luôn sắc nét dù phóng to cỡ nào. Chỉ có ảnh chụp hoặc trang scan mới giữ nguyên độ nét ban đầu.',faq4Q:'Có mở được file PDF và Word không?',faq4A:'Được, bạn chỉ cần kéo file thả vào cửa sổ FreeInk. Với PDF bạn viết tay thoải mái, còn với Word bạn sửa được cả chữ lẫn nét vẽ.',faq5Q:'Vì sao máy tính hiện cảnh báo khi mở FreeInk?',faq5A:'Windows và macOS luôn cảnh báo các ứng dụng chưa mua chứng chỉ nhà phát triển trả phí, mà FreeInk hiện chưa có. Bạn chỉ nên bấm tiếp nếu tải từ đúng trang này. Trang Hỗ trợ có hướng dẫn chi tiết cần bấm nút nào.',faq6Q:'Làm sao để cập nhật bản mới?',faq6A:'Bạn không cần làm gì cả: FreeInk tự tải bản mới và cài khi bạn đóng ứng dụng. Mọi ghi chú đều được giữ nguyên.',moreQuestions:'Vẫn cần hỗ trợ?',readManual:'Xem trang Hỗ trợ',closingTitle:'Bắt đầu|viết ngay.',closingDesc:'Tải về, mở lên và viết. Chỉ đơn giản vậy thôi.',closingButton:'Tải FreeInk miễn phí',footerDesc:'Ứng dụng viết tay miễn phí.',footerSource:'Mã nguồn',footerManual:'Hướng dẫn',footerLicense:'Giấy phép MIT',footerIndependent:'Dự án mã nguồn mở độc lập.',macUnavailable:'Xem bản Mac',macVersionUnavailable:'Xem các bản phát hành',pageTitle:'FreeInk – Ứng dụng ghi chú viết tay và PDF miễn phí cho Windows và Mac',pageDescription:'Viết tay, chừa chỗ trong PDF và sửa file Word ngay cả khi không có mạng. FreeInk là ứng dụng ghi chú miễn phí, mã nguồn mở cho Windows và Mac.'
 }
};
const storageKey='freeink-website-language';let currentLang='en';let macAvailable=true;
function lineBreakText(node,value){const parts=value.split('|');node.replaceChildren();parts.forEach((s,i)=>{if(i)node.append(document.createElement('br'));node.append(document.createTextNode(s))})}
function translateNode(node,value,key){if(key==='featuresTitle'||key==='closingTitle'){lineBreakText(node,value);return}if(node.querySelector('svg, span')){for(const child of node.childNodes){if(child.nodeType===Node.TEXT_NODE){child.nodeValue=value;return}}}node.textContent=value}
const bilingual = [...document.querySelectorAll('[data-vi]')].map(node => [node, node.textContent]);
const englishTitle = document.title;
const description = document.querySelector('meta[name="description"]');
const englishDescription = description.content;
const menu = document.querySelector('.menu-toggle');
const links = document.getElementById('nav-content');

function setMenu(open) {
  links.classList.toggle('is-open', open);
  menu.setAttribute('aria-expanded', String(open));
  const labels = currentLang === 'vi' ? ['Mở menu', 'Đóng menu'] : ['Open navigation', 'Close navigation'];
  menu.setAttribute('aria-label', labels[Number(open)]);
}

function setLanguage(lang) {
  currentLang = lang === 'vi' ? 'vi' : 'en';
  const vi = currentLang === 'vi';
  const dict = translations[currentLang];
  document.documentElement.lang = currentLang;
  document.querySelectorAll('[data-i18n]').forEach(node => {
    const key = node.dataset.i18n;
    if (Object.hasOwn(dict, key)) translateNode(node, dict[key], key);
  });
  bilingual.forEach(([node,en]) => { node.textContent = vi ? node.dataset.vi : en; });
  document.querySelectorAll('.lang-btn').forEach(button => {
    const active = button.dataset.lang === currentLang;
    button.classList.toggle('is-active', active);
    button.setAttribute('aria-pressed', String(active));
  });
  document.title = vi ? document.body.dataset.titleVi || dict.pageTitle : englishTitle;
  description.content = vi ? document.body.dataset.descriptionVi || dict.pageDescription : englishDescription;
  document.querySelector('.nav-shell').ariaLabel = vi ? 'Điều hướng chính' : 'Primary navigation';
  document.querySelector('.language-picker').ariaLabel = vi ? 'Ngôn ngữ' : 'Website language';
  document.querySelectorAll('.contents').forEach(node => node.ariaLabel = vi ? 'Trong trang này' : 'On this page');
  setMenu(links.classList.contains('is-open'));
  const shot = document.getElementById('preview-image');
  if (shot) {
    if (!shot.dataset.plate) shot.src = vi ? 'assets/freeink-editor-vi.png' : 'assets/freeink-editor.png';
    shot.alt = dict.previewAlt;
  }
  loadPlates();
  if (!macAvailable) {
    document.querySelector('#download-dmg [data-i18n]').textContent = dict.macUnavailable;
    document.querySelector('.download-mac [data-version]').textContent = dict.macVersionUnavailable;
  }
  document.dispatchEvent(new Event('languagechange'));
  try { localStorage.setItem(storageKey, currentLang); } catch {}
}
const url = new URL(location.href);
let preferred;
try { preferred = localStorage.getItem(storageKey); } catch {}
setLanguage(url.searchParams.get('lang') || preferred || ((navigator.language || "").startsWith('vi') ? 'vi' : 'en'));
document.querySelectorAll('.lang-btn').forEach(button => button.addEventListener('click', () => {
  setLanguage(button.dataset.lang);
  setMenu(false);
  const current = new URL(location.href);
  current.searchParams.set('lang',currentLang);
  history.replaceState(null,'',current);
}));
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
async function loadLatestRelease(){try{const controller=new AbortController();const timeout=setTimeout(()=>controller.abort(),5500);let resp;try{resp=await fetch('https://api.github.com/repos/freeink-app/freeink/releases/latest',{signal:controller.signal,headers:{Accept:'application/vnd.github+json'}})}finally{clearTimeout(timeout)}if(!resp.ok)return;const latest=await resp.json();if(latest.draft||latest.prerelease||!/^v\d+\.\d+\.\d+$/.test(latest.tag_name)||!Array.isArray(latest.assets))return;const assets=latest.assets;const find=(regex)=>assets.find(a=>regex.test(a.name)&&assetUrl(a));const portable=find(/^FreeInk-\d+\.\d+\.\d+-rust-windows-x64\.exe$/),exe=find(/^FreeInk-\d+\.\d+\.\d+-setup\.exe$/)||portable,dmg=find(/^FreeInk-\d+\.\d+\.\d+-rust-macos-arm64\.dmg$/);setLink('hero-windows',exe?assetUrl(exe):releasePage);setLink('download-exe',exe?assetUrl(exe):releasePage);setLink('download-portable',portable?assetUrl(portable):releasePage);setLink('download-dmg',dmg?assetUrl(dmg):releasePage);document.querySelectorAll('.download-windows [data-version]').forEach(el=>el.textContent=latest.tag_name);macAvailable=Boolean(dmg);document.querySelector('.download-mac [data-version]').textContent=dmg?latest.tag_name:translations[currentLang].macVersionUnavailable;const macLabel=document.querySelector('#download-dmg [data-i18n]');if(macLabel)macLabel.textContent=translations[currentLang][dmg?'macDmg':'macUnavailable'];}catch(error){/* Fallback links to the last verified assets remain usable. */}}
if (document.getElementById("download-exe")) loadLatestRelease();
})();
