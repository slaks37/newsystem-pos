// Keep all tabs on the same outbox. Never copy or delete a register's pending sales.
const current = 'newsystem_pos_local_v1';
const stores = ['kv_meta', 'products', 'tx_outbox', 'transactions', 'applied_events'];

function isRegister(name) {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(name);
    // A database removed after enumeration must not be recreated here.
    request.onupgradeneeded = () => request.transaction.abort();
    request.onerror = () => reject(request.error);
    request.onsuccess = () => {
      const db = request.result;
      const valid = stores.every(store => db.objectStoreNames.contains(store));
      db.close();
      resolve(valid);
    };
  });
}

export async function selectDatabase() {
  if (!indexedDB.databases) return current;
  const databases = await indexedDB.databases();
  const matches = [];
  for (const {name} of databases) {
    if (name?.endsWith('_os_local_v1') && await isRegister(name)) matches.push(name);
  }
  if (matches.length && (matches.length > 1 || databases.some(db => db.name === current))) {
    throw new Error('Ada beberapa penyimpanan kasir. Jangan hapus data browser.');
  }
  return matches[0] ?? current;
}
