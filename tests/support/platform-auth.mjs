import assert from 'node:assert/strict';
import { createHmac } from 'node:crypto';

export function totp(secretBase32, offset = 0) {
  const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
  let buffer = 0;
  let bits = 0;
  const bytes = [];
  for (const char of secretBase32) {
    const value = alphabet.indexOf(char);
    assert.ok(value >= 0, 'Authenticator setup key must be Base32');
    buffer = (buffer << 5) | value;
    bits += 5;
    if (bits >= 8) {
      bits -= 8;
      bytes.push((buffer >> bits) & 255);
    }
  }
  const counter = Buffer.alloc(8);
  counter.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30_000) + offset));
  const mac = createHmac('sha1', Buffer.from(bytes)).update(counter).digest();
  return String((mac.readUInt32BE(mac[19] & 15) & 0x7fffffff) % 1_000_000).padStart(6, '0');
}

export async function enrollPlatform(request, credentials, enrollmentCode) {
  const body = { ...credentials, enrollment_code: enrollmentCode };
  const started = await request('POST', '/api/v1/platform/auth/mfa/enroll', null, body);
  assert.equal(started.status, 200, JSON.stringify(started.json));
  const seed = started.json.secret_base32;
  const enrolled = await request('POST', '/api/v1/platform/auth/mfa/enroll', null, {
    ...body, totp_code: totp(seed, -1),
  });
  assert.equal(enrolled.status, 200, JSON.stringify(enrolled.json));
  const loggedIn = await request('POST', '/api/v1/platform/auth/login', null, {
    ...credentials, mfa_code: totp(seed),
  });
  assert.equal(loggedIn.status, 200, JSON.stringify(loggedIn.json));
  return { ...loggedIn.json, seed, recoveryCodes: enrolled.json.recovery_codes };
}
