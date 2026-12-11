(() => {
  let started = false;
  function measure(event) {
    import('/site/journey/analytics.js').then(({trackJourney}) => trackJourney(event)).catch(() => {});
  }
  const productsBySector = {
    food: [['Es Kopi Susu', 25000n], ['Roti Bakar', 18000n], ['Nasi Ayam', 32000n]],
    retail: [['Semen Merek A 50 kg', 68000n], ['Semen Merek B 50 kg', 64000n], ['Pipa PVC 1 inci', 45000n]],
    minimarket: [['Beras 1 kg', 17000n], ['Minyak 1 L', 21000n], ['Gula 1 kg', 18500n]],
    laundry: [['Cuci Setrika per Kg', 9000n], ['Cuci Sepatu', 40000n], ['Cuci Selimut', 30000n]],
    carwash: [['Cuci Mobil', 55000n], ['Cuci Motor', 18000n], ['Vakum Interior', 35000n]],
    salon: [['Potong Rambut', 45000n], ['Keramas', 25000n], ['Paket Potong & Keramas', 62000n]],
  };
  const id = (name) => document.getElementById('demo-' + name);
  const el = (tag, text) => {
    const element = document.createElement(tag);
    element.textContent = text;
    return element;
  };
  const format = new Intl.NumberFormat('id-ID', {
    style: 'currency', currency: 'IDR', maximumFractionDigits: 0,
  });
  const quantities = new Map();
  const sector = id('sector');
  const requestedSector = new URLSearchParams(location.search).get('sector');
  if (Object.hasOwn(productsBySector, requestedSector)) sector.value = requestedSector;
  const message = id('message');
  const cash = id('cash');
  const receipt = id('receipt');
  const products = () => productsBySector[sector.value];
  const items = () => [...quantities].map(([index, quantity]) => {
    const [name, price] = products()[index];
    return { index, name, quantity, subtotal: price * BigInt(quantity) };
  });
  const total = () => items().reduce((sum, item) => sum + item.subtotal, 0n);

  function renderCart(focusIndex, focusAction) {
    id('empty').hidden = quantities.size > 0;
    id('checkout').disabled = quantities.size === 0;
    id('total').textContent = format.format(total());
    id('cart').replaceChildren();

    for (const { index, name, quantity, subtotal } of items()) {
      const row = el('li', '');
      row.append(el('span', name), el('b', format.format(subtotal)));
      const controls = el('div', '');
      controls.className = 'demo-controls';
      for (const [delta, action, character] of [[-1, 'Kurangi', '−'], [1, 'Tambah', '+']]) {
        const button = el('button', character);
        button.type = 'button';
        button.setAttribute('aria-label', action + ' ' + name);
        button.disabled = delta > 0 && quantity >= 99;
        button.addEventListener('click', () => adjust(index, delta, action));
        controls.append(button);
      }
      controls.insertBefore(el('span', String(quantity)), controls.lastChild);
      row.append(controls);
      id('cart').append(row);
      if (index === focusIndex) {
        const actionButton = [...controls.querySelectorAll('button')].find((button) =>
          button.getAttribute('aria-label').startsWith(focusAction),
        );
        (actionButton?.disabled ? controls.querySelector('button') : actionButton)?.focus();
      }
    }
    if (focusAction && !quantities.has(focusIndex)) {
      id('products').children[focusIndex].querySelector('button').focus();
    }
  }

  function adjust(index, delta, focusAction) {
    if (!started) {
      started = true;
      measure('demo_started');
    }
    const next = Math.max(0, Math.min(99, (quantities.get(index) ?? 0) + delta));
    if (next === 0) quantities.delete(index);
    else quantities.set(index, next);
    renderCart(index, focusAction);
    message.textContent = products()[index][0] + ' di keranjang: ' + next + '.';
  }

  function renderProducts() {
    id('products').replaceChildren();
    products().forEach(([name, price], index) => {
      const row = el('li', '');
      row.append(el('h3', name), el('p', format.format(price)));
      const add = el('button', 'Tambah');
      add.type = 'button';
      add.setAttribute('aria-label', 'Masukkan ' + name + ' ke keranjang');
      add.addEventListener('click', () => adjust(index, 1));
      row.append(add);
      id('products').append(row);
    });
  }

  sector.addEventListener('change', () => {
    quantities.clear();
    receipt.hidden = true;
    cash.value = '';
    renderProducts();
    renderCart();
    message.textContent = 'Katalog diperbarui dan keranjang dikosongkan.';
  });

  id('pay').addEventListener('submit', (event) => {
    event.preventDefault();
    const amount = /^\d{1,9}$/.test(cash.value) ? BigInt(cash.value) : null;
    const sales = total();
    if (quantities.size === 0 || amount === null || amount < sales) {
      message.textContent = 'Masukkan uang tunai minimal ' + format.format(sales) + '.';
      cash.focus();
      return;
    }

    id('receipt-items').replaceChildren(...items().map(({name, quantity, subtotal}) =>
      el('li', quantity + ' × ' + name + ' · ' + format.format(subtotal)),
    ));
    const receiptStats = [['Penjualan tercatat', sales], ['Tunai diterima', amount], ['Kembalian', amount - sales]];
    receipt.querySelector('dl').replaceChildren(...receiptStats.flatMap(([label, value]) =>
      [el('dt', label), el('dd', format.format(value))],
    ));
    receipt.hidden = false;
    quantities.clear();
    cash.value = '';
    renderCart();
    message.textContent = 'Simulasi transaksi pertamamu berhasil.';
    id('receipt-title').focus();
    measure('demo_completed');
  });

  renderProducts();
  renderCart();
  id('pos').hidden = false;
})();
