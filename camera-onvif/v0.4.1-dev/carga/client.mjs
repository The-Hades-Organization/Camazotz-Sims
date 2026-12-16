// Cliente de carga que faz o que um cliente de eventos ONVIF típico faz: WS-UsernameToken com digest,
// CreatePullPointSubscription (PT60S) em /onvif/event_service e PullMessages (PT5S, limite 10) em loop no endereço
// devolvido. Uso: node client.mjs HOST BASE_PORT N SECONDS
import http from 'node:http';
import crypto from 'node:crypto';

const [host, base, n, seconds] = [process.argv[2], +process.argv[3], +process.argv[4], +process.argv[5]];
const agent = new http.Agent({ keepAlive: true, maxSockets: 4 });
const stats = { subscribed: 0, subscribeFail: 0, heartbeats: 0, pullFail: 0, events: 0, lat: [] };

function soap(body) {
  const nonce = crypto.randomBytes(16);
  const created = new Date().toISOString();
  const digest = crypto.createHash('sha1').update(Buffer.concat([nonce, Buffer.from(created), Buffer.from('sim')])).digest('base64');
  return `<?xml version="1.0" encoding="UTF-8"?><s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope" xmlns:wsa="http://www.w3.org/2005/08/addressing" xmlns:tev="http://www.onvif.org/ver10/events/wsdl" xmlns:wsnt="http://docs.oasis-open.org/wsn/b-2" xmlns:tns1="http://www.onvif.org/onvif/ver10/topics"><s:Header><Security s:mustUnderstand="1" xmlns="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd"><UsernameToken><Username>sim</Username><Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordDigest">${digest}</Password><Nonce EncodingType="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-soap-message-security-1.0#Base64Binary">${nonce.toString('base64')}</Nonce><Created xmlns="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd">${created}</Created></UsernameToken></Security></s:Header><s:Body>${body}</s:Body></s:Envelope>`;
}

function post(url, body) {
  return new Promise((resolve, reject) => {
    const data = soap(body);
    const req = http.request(url, { method: 'POST', agent, timeout: 30000, headers: { 'Content-Type': 'application/soap+xml; charset=utf-8;', 'Content-Length': Buffer.byteLength(data) } }, (res) => {
      let text = '';
      res.on('data', (c) => (text += c));
      res.on('end', () => (res.statusCode === 200 ? resolve(text) : reject(new Error(`HTTP ${res.statusCode}`))));
    });
    req.on('timeout', () => req.destroy(new Error('timeout')));
    req.on('error', reject);
    req.end(data);
  });
}

const end = Date.now() + seconds * 1000;
async function camera(i) {
  while (Date.now() < end) {
    let address;
    try {
      const text = await post(`http://${host}:${base + i}/onvif/event_service`, '<tev:CreatePullPointSubscription><tev:InitialTerminationTime>PT60S</tev:InitialTerminationTime></tev:CreatePullPointSubscription>');
      address = /<wsa:Address>([^<]+)</.exec(text)[1];
      stats.subscribed++;
    } catch {
      stats.subscribeFail++;
      await new Promise((r) => setTimeout(r, 2000));
      continue;
    }
    while (Date.now() < end) {
      const start = Date.now();
      try {
        const text = await post(address, '<tev:PullMessages><tev:Timeout>PT5S</tev:Timeout><tev:MessageLimit>10</tev:MessageLimit></tev:PullMessages>');
        if (!text.includes('PullMessagesResponse')) throw new Error('bad body');
        stats.events += (text.match(/NotificationMessage>/g) || []).length / 2;
        stats.heartbeats++;
        stats.lat.push(Date.now() - start);
      } catch {
        stats.pullFail++;
        break;
      }
    }
  }
}

const t0 = Date.now();
await Promise.all(Array.from({ length: n }, (_, i) => camera(i)));
stats.lat.sort((a, b) => a - b);
const p = (q) => stats.lat[Math.floor(q * (stats.lat.length - 1))];
console.log(JSON.stringify({ n, seconds: (Date.now() - t0) / 1000, subscribed: stats.subscribed, subscribeFail: stats.subscribeFail, heartbeats: stats.heartbeats, pullFail: stats.pullFail, events: stats.events, heartbeatsPerCamPer15s: +(stats.heartbeats / n / (seconds / 15)).toFixed(2), latP50: p(0.5), latP99: p(0.99), latMax: stats.lat.at(-1) }));
