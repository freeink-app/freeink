/* The form of report.html. The server is report-server/ in the main branch. */
(() => {
'use strict';
const form = document.getElementById('report'), status = form.querySelector('.report-status'), button = form.querySelector('button');
const TEXTS = {
  sending: ['Sending…', 'Đang gửi…'],
  204: ['Sent—thank you!', 'Đã gửi. Cảm ơn bạn nhé!'],
  400: ['Please double-check your email address.', 'Vui lòng kiểm tra lại địa chỉ email.'],
  429: ['Too many messages sent. Please try again in a minute.', 'Bạn gửi hơi nhanh. Hãy thử lại sau một phút nhé.'],
  failed: ['Couldn’t send your message. Your text is still here—try again or use GitHub.', 'Chưa gửi được. Nội dung của bạn vẫn còn đây: hãy thử lại hoặc báo trên GitHub.'],
};
let state;
const show = () => { status.textContent = state ? TEXTS[state][Number(document.documentElement.lang === 'vi')] : ''; };
const tell = next => { state = next in TEXTS ? next : 'failed'; show(); };
document.addEventListener('languagechange', show);
// The click also goes on to the form.
document.getElementById('ask-invite').addEventListener('click', () => {
  const request = ['Please send me an invitation to FreeInk Cloud.', 'Cho mình xin lời mời dùng FreeInk Cloud nhé.'][Number(document.documentElement.lang === 'vi')];
  if (!form.message.value.includes(request)) form.message.value = `${request}\n${form.message.value}`;
  form.email.required = true;
});
form.addEventListener('submit', async event => {
  event.preventDefault();
  button.disabled = true;
  tell('sending');
  try {
    const answer = await fetch('api/report', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ source: 'website', ...Object.fromEntries(new FormData(form)) }),
    });
    if (answer.status === 204) { form.reset(); form.email.required = false; }
    tell(answer.status);
  } catch { tell('failed'); }
  button.disabled = false;
});
})();
