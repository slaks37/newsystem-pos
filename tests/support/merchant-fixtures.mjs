import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';

export function apiFixture(request) {
  return async (path, token, body) => {
    const response = await request(path, {
      method: body === undefined ? 'GET' : 'POST',
      headers: {
        ...(token && { Authorization: 'Bearer ' + token }),
        ...(body && { 'Content-Type': 'application/json' }),
      },
      body: body && JSON.stringify(body),
    });
    return { status: response.status, data: await response.json() };
  };
}

export async function registerMerchantFixture(api, merchant_name) {
  const email = `pos-qa-${randomUUID()}@newsystem-pos.test`;
  const password = `QA-${randomUUID()}!a`;
  const owner = await api('/api/v1/auth/register', null, {
    merchant_name, outlet_name: 'Cabang QA', sector: 'retail',
    owner_name: 'Pemilik', email, password, device_name: 'Fixture',
  });
  assert.equal(owner.status, 201);
  return { email, password, token: owner.data.token };
}

