// Sends the reports from the website and from the app to the maintainer by e-mail. It keeps nothing.

const LONGEST = 64_000;
const answer = status => new Response(null, { status });
const text = (value, most) => typeof value === 'string' ? value.trim().slice(0, most) : '';
const line = (value, most) => text(value, most).replace(/[\s\p{Cc}]+/gu, ' ');

export default {
  async fetch(request, env) {
    if (request.method !== 'POST') return answer(405);
    // Other websites cannot send this type from the browser of a visitor.
    if (!request.headers.get('Content-Type')?.startsWith('application/json')) return answer(415);
    if (Number(request.headers.get('Content-Length')) > LONGEST) return answer(413);
    const { success } = await env.LIMIT.limit({ key: request.headers.get('CF-Connecting-IP') ?? '' });
    if (!success) return answer(429);

    // Count bytes before decoding, even when the request has no Content-Length.
    if (!request.body) return answer(400);
    const bytes = new Uint8Array(LONGEST);
    let size = 0;
    let report;
    try {
      for await (const chunk of request.body) {
        if (size + chunk.byteLength > LONGEST) return answer(413);
        bytes.set(chunk, size);
        size += chunk.byteLength;
      }
      report = JSON.parse(new TextDecoder().decode(bytes.subarray(0, size)));
    } catch { return answer(400); }
    const message = text(report?.message, 5_000), email = text(report?.email, 254);
    if (!message || email && !/^[^\s@<>,;"]+@[^\s@<>,;"]+\.[^\s@<>,;"]+$/.test(email)) return answer(400);
    // A field that people do not see. Only programs fill it in.
    if (report.website) return answer(204);

    const source = report.source === 'app' ? 'app' : 'website';
    const version = line(report.version, 40), log = text(report.log, 30_000);
    const system = line(report.system, 300) || line(request.headers.get('User-Agent'), 300);
    const body = [
      message,
      '',
      '--',
      `From: ${email || 'no address given'}`,
      `Sent with: the ${source}`,
      `FreeInk: ${version || 'not given'}`,
      `System: ${system}`,
      ...log ? ['', 'crash.log:', log] : [],
    ].join('\n');
    try {
      await env.EMAIL.send({
        to: env.REPORT_TO,
        from: { email: env.FROM, name: 'FreeInk reports' },
        ...email && { replyTo: email },
        subject: `[FreeInk ${version || source}] ${line(message.slice(0, 80), 80)}`,
        text: body,
      });
    } catch (error) {
      console.error(error.code, error.message);
      return answer(502);
    }
    return answer(204);
  },
};
