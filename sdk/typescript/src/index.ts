import type { components } from './openapi.js';

export type Schemas = components['schemas'];
export type IntegrationToken = Schemas['IntegrationTokenResponse'];
export type ProductInput = Schemas['CreateProductRequest'];

export interface ClientOptions {
  baseUrl?: string;
  accessToken?: string;
  timeoutMs?: number;
  maxRetries?: number;
  maxRetryDelayMs?: number;
  fetch?: typeof fetch;
}

export interface ApiResponse<T> {
  data: T;
  requestId: string | null;
}

export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
    message: string,
    readonly requestId: string | null,
    readonly retryAfterMs: number | null,
  ) {
    super(message);
    this.name = 'ApiError';
  }
}

export class PosClient {
  private readonly baseUrl: URL;
  private readonly transport: typeof fetch;
  private readonly timeoutMs: number;
  private readonly maxRetries: number;
  private readonly maxRetryDelayMs: number;
  #accessToken?: string;

  constructor(options: ClientOptions = {}) {
    this.baseUrl = new URL(options.baseUrl ?? 'https://pos.newsystem.space');
    const local = ['localhost', '127.0.0.1', '[::1]'].includes(this.baseUrl.hostname);
    if (this.baseUrl.username || this.baseUrl.password || this.baseUrl.search || this.baseUrl.hash
      || (this.baseUrl.protocol !== 'https:' && !(local && this.baseUrl.protocol === 'http:'))) {
      throw new TypeError('Use HTTPS or a local loopback address for the POS API.');
    }
    this.transport = options.fetch ?? globalThis.fetch.bind(globalThis);
    this.timeoutMs = boundedInteger(options.timeoutMs ?? 10_000, 1, 120_000);
    this.maxRetries = boundedInteger(options.maxRetries ?? 2, 0, 5);
    this.maxRetryDelayMs = boundedInteger(options.maxRetryDelayMs ?? 2_000, 0, 60_000);
    this.#accessToken = options.accessToken;
  }

  static fromEnvironment(env: Record<string, string | undefined>, options: ClientOptions = {}) {
    return new PosClient({ baseUrl: env.NEWSYSTEM_POS_BASE_URL, accessToken: env.NEWSYSTEM_POS_TOKEN, ...options });
  }

  setAccessToken(token?: string) {
    this.#accessToken = token;
  }

  listProducts(): Promise<ApiResponse<Schemas['CatalogResponse']>> {
    return this.request('GET', '/api/v1/catalog/products');
  }

  createProduct(input: ProductInput): Promise<ApiResponse<Schemas['CreateProductResponse']>> {
    if (!input.idempotency_key.trim()) throw new TypeError('A product idempotency key is required.');
    return this.request('POST', '/api/v1/catalog/products', JSON.stringify(input), true);
  }

  listTransactions(options: { beforeSeq?: number; limit?: number } = {}): Promise<ApiResponse<Schemas['SalesPage']>> {
    const query = new URLSearchParams();
    if (options.beforeSeq !== undefined) query.set('before_seq', String(boundedInteger(options.beforeSeq, 1, Number.MAX_SAFE_INTEGER)));
    if (options.limit !== undefined) query.set('limit', String(boundedInteger(options.limit, 1, 100)));
    return this.request('GET', '/api/v1/sales' + (query.size ? '?' + query : ''));
  }

  async *iterateTransactions(pageSize = 100): AsyncGenerator<Schemas['SaleTransactionDto']> {
    let beforeSeq: number | undefined;
    do {
      const { data } = await this.listTransactions({ beforeSeq, limit: pageSize });
      yield* data.sales;
      if (data.next_before_seq !== null && beforeSeq !== undefined && data.next_before_seq >= beforeSeq) {
        throw new Error('POS API pagination cursor did not advance.');
      }
      beforeSeq = data.next_before_seq ?? undefined;
    } while (beforeSeq !== undefined);
  }

  getTransactionDetails(saleId: string): Promise<ApiResponse<Schemas['SaleTransactionDto']>> {
    return this.request('GET', '/api/v1/sales/' + pathSegment(saleId));
  }

  listCashierShifts(before?: string): Promise<ApiResponse<Schemas['CashierShiftList']>> {
    return this.request('GET', '/api/v1/cashier/shifts' + cursorQuery(before));
  }

  getCashierShift(id: string, before?: string): Promise<ApiResponse<Schemas['CashierShiftDetail']>> {
    return this.request('GET', '/api/v1/cashier/shifts/' + pathSegment(id) + cursorQuery(before));
  }

  openCashierShift(input: Schemas['OpenCashierShift']): Promise<ApiResponse<Schemas['CashierShift']>> {
    return this.shiftCommand('', input);
  }

  recordCashierMovement(id: string, input: Schemas['RecordCashierMovement']): Promise<ApiResponse<Schemas['CashierShift']>> {
    return this.shiftCommand('/' + pathSegment(id) + '/movements', input);
  }

  closeCashierShift(id: string, input: Schemas['CloseCashierShift']): Promise<ApiResponse<Schemas['CashierShift']>> {
    return this.shiftCommand('/' + pathSegment(id) + '/close', input);
  }

  approveCashierShift(id: string, input: Schemas['ApproveCashierShift']): Promise<ApiResponse<Schemas['CashierShift']>> {
    return this.shiftCommand('/' + pathSegment(id) + '/approve', input);
  }

  private shiftCommand(suffix: string, input: { idempotency_key: string }): Promise<ApiResponse<Schemas['CashierShift']>> {
    if (!input.idempotency_key.trim()) throw new TypeError('A shift idempotency key is required.');
    return this.request('POST', '/api/v1/cashier/shifts' + suffix, JSON.stringify(input), true);
  }

  listStocktakes(before?: string): Promise<ApiResponse<Schemas['StocktakePage']>> {
    return this.request('GET', '/api/v1/inventory/stocktakes' + cursorQuery(before));
  }

  getStocktake(id: string): Promise<ApiResponse<Schemas['Stocktake']>> {
    return this.request('GET', '/api/v1/inventory/stocktakes/' + pathSegment(id));
  }

  startStocktake(input: Schemas['StartStocktake']): Promise<ApiResponse<Schemas['Stocktake']>> {
    return this.stocktakeCommand('', input);
  }

  saveStocktake(id: string, input: Schemas['SaveStocktake']): Promise<ApiResponse<Schemas['Stocktake']>> {
    return this.stocktakeCommand('/' + pathSegment(id) + '/counts', input);
  }

  applyStocktake(id: string, input: Schemas['FinalizeStocktake']): Promise<ApiResponse<Schemas['Stocktake']>> {
    return this.stocktakeCommand('/' + pathSegment(id) + '/apply', input);
  }

  cancelStocktake(id: string, input: Schemas['FinalizeStocktake']): Promise<ApiResponse<Schemas['Stocktake']>> {
    return this.stocktakeCommand('/' + pathSegment(id) + '/cancel', input);
  }

  private stocktakeCommand(suffix: string, input: { idempotency_key: string }): Promise<ApiResponse<Schemas['Stocktake']>> {
    if (!input.idempotency_key.trim()) throw new TypeError('A stocktake idempotency key is required.');
    return this.request('POST', '/api/v1/inventory/stocktakes' + suffix, JSON.stringify(input), true);
  }

  commitCashSale(input: Schemas['PushCashSaleCommand']): Promise<ApiResponse<Schemas['PushSaleResponse']>> {
    if (!input.idempotency_key.trim()) throw new TypeError('A sale idempotency key is required.');
    return this.request('POST', '/api/v1/sync/push', JSON.stringify(input), true);
  }

  refundSale(id: string, input: Schemas['RefundSaleRequest']): Promise<ApiResponse<Schemas['RefundSaleResponse']>> {
    if (!input.idempotency_key.trim()) throw new TypeError('A refund idempotency key is required.');
    return this.request('POST', '/api/v1/sales/' + pathSegment(id) + '/refund', JSON.stringify(input), true);
  }

  listSupplierPayables(before?: string): Promise<ApiResponse<Schemas['SupplierPayablePage']>> {
    return this.request('GET', '/api/v1/finance/supplier-payables' + cursorQuery(before));
  }

  getSupplierPayable(id: string, before?: string): Promise<ApiResponse<Schemas['SupplierPayableDetail']>> {
    return this.request('GET', '/api/v1/finance/supplier-payables/' + pathSegment(id) + cursorQuery(before));
  }

  recordSupplierPayment(id: string, input: Schemas['RecordSupplierPayment']): Promise<ApiResponse<Schemas['SupplierPayableDetail']>> {
    return this.supplierPayment(pathSegment(id) + '/payments', input);
  }

  reverseSupplierPayment(id: string, paymentId: string, input: Schemas['ReverseSupplierPayment']): Promise<ApiResponse<Schemas['SupplierPayableDetail']>> {
    return this.supplierPayment(pathSegment(id) + '/payments/' + pathSegment(paymentId) + '/reverse', input);
  }

  private supplierPayment(suffix: string, input: { idempotency_key: string }): Promise<ApiResponse<Schemas['SupplierPayableDetail']>> {
    if (!input.idempotency_key.trim()) throw new TypeError('A supplier payment idempotency key is required.');
    return this.request('POST', '/api/v1/finance/supplier-payables/' + suffix, JSON.stringify(input), true);
  }

  listExpenses(before?: string): Promise<ApiResponse<Schemas['ExpensePage']>> {
    return this.request('GET', '/api/v1/finance/expenses' + cursorQuery(before));
  }

  getExpense(id: string): Promise<ApiResponse<Schemas['ExpenseEntry']>> {
    return this.request('GET', '/api/v1/finance/expenses/' + pathSegment(id));
  }

  createExpense(input: Schemas['CreateExpense']): Promise<ApiResponse<Schemas['ExpenseEntry']>> {
    return this.expenseCommand('', input);
  }

  reverseExpense(id: string, input: Schemas['ReverseExpense']): Promise<ApiResponse<Schemas['ExpenseEntry']>> {
    return this.expenseCommand('/' + pathSegment(id) + '/reverse', input);
  }

  getPeriodFinance(from: string, through: string): Promise<ApiResponse<Schemas['PeriodFinanceSummary']>> {
    return this.request('GET', '/api/v1/finance/period-summary?' + new URLSearchParams({ from, through }).toString());
  }

  private expenseCommand(suffix: string, input: { idempotency_key: string }): Promise<ApiResponse<Schemas['ExpenseEntry']>> {
    if (!input.idempotency_key.trim()) throw new TypeError('An expense idempotency key is required.');
    return this.request('POST', '/api/v1/finance/expenses' + suffix, JSON.stringify(input), true);
  }

  getGrowthProfile(): Promise<ApiResponse<Schemas['GrowthProfile']>> {
    return this.request('GET', '/api/v1/growth/profile');
  }

  createGrowthTarget(input: Schemas['CreateGrowthTarget']): Promise<ApiResponse<Schemas['GrowthTarget']>> {
    if (!input.idempotency_key.trim()) throw new TypeError('A growth target idempotency key is required.');
    return this.request('POST', '/api/v1/growth/targets', JSON.stringify(input), true);
  }

  archiveGrowthTarget(id: string): Promise<ApiResponse<Schemas['GrowthTargetArchive']>> {
    return this.request('POST', '/api/v1/growth/targets/' + pathSegment(id) + '/archive', undefined, true);
  }

  listPurchases(before?: string): Promise<ApiResponse<Schemas['PurchasePage']>> {
    return this.request('GET', '/api/v1/inventory/purchases' + cursorQuery(before));
  }

  getPurchase(id: string): Promise<ApiResponse<Schemas['PurchaseOrder']>> {
    return this.request('GET', '/api/v1/inventory/purchases/' + pathSegment(id));
  }

  createPurchase(input: Schemas['CreatePurchase']): Promise<ApiResponse<Schemas['PurchaseOrder']>> {
    return this.purchaseCommand('', input);
  }

  approvePurchase(id: string, input: Schemas['UpdatePurchaseStatus']): Promise<ApiResponse<Schemas['PurchaseOrder']>> {
    return this.purchaseCommand('/' + pathSegment(id) + '/approve', input);
  }

  cancelPurchase(id: string, input: Schemas['UpdatePurchaseStatus']): Promise<ApiResponse<Schemas['PurchaseOrder']>> {
    return this.purchaseCommand('/' + pathSegment(id) + '/cancel', input);
  }

  receivePurchase(id: string, input: Schemas['ReceivePurchase']): Promise<ApiResponse<Schemas['PurchaseOrder']>> {
    return this.purchaseCommand('/' + pathSegment(id) + '/receive', input);
  }

  private purchaseCommand(suffix: string, input: { idempotency_key: string }): Promise<ApiResponse<Schemas['PurchaseOrder']>> {
    if (!input.idempotency_key.trim()) throw new TypeError('A purchase idempotency key is required.');
    return this.request('POST', '/api/v1/inventory/purchases' + suffix, JSON.stringify(input), true);
  }

  listSuppliers(options: { afterCode?: string; query?: string; status?: 'all' | 'active' | 'archived' } = {}):
    Promise<ApiResponse<Schemas['SupplierPage']>> {
    const query = new URLSearchParams();
    if (options.afterCode !== undefined) query.set('after_code', options.afterCode);
    if (options.query !== undefined) query.set('q', options.query);
    if (options.status !== undefined) query.set('status', options.status);
    return this.request('GET', '/api/v1/inventory/suppliers' + (query.size ? '?' + query : ''));
  }

  getSupplier(id: string): Promise<ApiResponse<Schemas['Supplier']>> {
    return this.request('GET', '/api/v1/inventory/suppliers/' + pathSegment(id));
  }

  createSupplier(input: Schemas['CreateSupplier']): Promise<ApiResponse<Schemas['Supplier']>> {
    if (!input.idempotency_key.trim()) throw new TypeError('A supplier idempotency key is required.');
    return this.request('POST', '/api/v1/inventory/suppliers', JSON.stringify(input), true);
  }

  updateSupplier(id: string, input: Schemas['UpdateSupplier']): Promise<ApiResponse<Schemas['Supplier']>> {
    if (!input.idempotency_key.trim()) throw new TypeError('A supplier idempotency key is required.');
    return this.request('PUT', '/api/v1/inventory/suppliers/' + pathSegment(id), JSON.stringify(input), true);
  }

  getInventorySummary(): Promise<ApiResponse<Schemas['InventorySummary']>> {
    return this.request('GET', '/api/v1/inventory/summary');
  }

  getProductStock(productId: string): Promise<ApiResponse<Schemas['ProductStockSnapshot']>> {
    return this.request('GET', '/api/v1/inventory/products/' + pathSegment(productId));
  }

  getStockMovements(): Promise<ApiResponse<Schemas['InventoryLedger']>> {
    return this.request('GET', '/api/v1/inventory/ledger');
  }

  getSalesSummary(): Promise<ApiResponse<Schemas['FinancialReportSummaryDto']>> {
    return this.request('GET', '/api/v1/reports/summary');
  }

  getProfitSummary(): Promise<ApiResponse<Schemas['FinancialReportSummaryDto']>> {
    return this.getSalesSummary();
  }

  listFinancialJournals(): Promise<ApiResponse<Schemas['FinancialJournals']>> {
    return this.request('GET', '/api/v1/finance/journals');
  }

  exchangeCode(clientId: string, code: string, redirectUri: string, codeVerifier: string) {
    return this.exchange({
      grant_type: 'authorization_code', client_id: clientId, code,
      redirect_uri: redirectUri, code_verifier: codeVerifier,
    });
  }

  refreshToken(clientId: string, refreshToken: string) {
    return this.exchange({ grant_type: 'refresh_token', client_id: clientId, refresh_token: refreshToken });
  }

  private exchange(fields: Record<string, string>): Promise<ApiResponse<IntegrationToken>> {
    return this.request('POST', '/api/v1/integrations/oauth/token', new URLSearchParams(fields), false);
  }

  private async request<T>(
    method: string, path: string, body?: string | URLSearchParams, replaySafe = method === 'GET',
  ): Promise<ApiResponse<T>> {
    const url = new URL(path, this.baseUrl);
    const headers: Record<string, string> = { Accept: 'application/json' };
    if (body instanceof URLSearchParams) {
      headers['Content-Type'] = 'application/x-www-form-urlencoded';
    } else {
      if (this.#accessToken) headers.Authorization = 'Bearer ' + this.#accessToken;
      if (body !== undefined) headers['Content-Type'] = 'application/json';
    }
    for (let attempt = 0; ; attempt++) {
      let response: Response;
      try {
        response = await this.transport(url, {
          method, body, headers, redirect: 'error', signal: AbortSignal.timeout(this.timeoutMs),
        });
      } catch {
        if (!replaySafe || attempt >= this.maxRetries) {
          throw new ApiError(0, 'TRANSPORT_ERROR', 'POS API request failed or timed out.', null, null);
        }
        await delay(this.retryDelay(attempt));
        continue;
      }
      const requestId = response.headers.get('X-Request-ID');
      const retryAfter = parseRetryAfter(response.headers.get('Retry-After'));
      if (!response.ok) {
        const next = retryAfter ?? this.retryDelay(attempt);
        if (replaySafe && attempt < this.maxRetries && next <= this.maxRetryDelayMs
          && [429, 500, 502, 503, 504].includes(response.status)) {
          await response.body?.cancel();
          await delay(next);
          continue;
        }
        const problem = await response.json().catch(() => ({})) as Partial<Schemas['ApiErrorBody'] & Schemas['OAuthError']>;
        throw new ApiError(response.status, problem.code ?? problem.error ?? 'HTTP_ERROR',
          problem.message ?? problem.error_description ?? 'POS API returned an error.', requestId, retryAfter);
      }
      try {
        const data: T = JSON.parse(await response.text(), (key, value: unknown) => {
          if (typeof value === 'number' && /_(idr|milli)$/.test(key) && !Number.isSafeInteger(value)) {
            throw new Error('Unsafe fixed-point value');
          }
          return value;
        });
        return { data, requestId };
      } catch {
        throw new ApiError(response.status, 'INVALID_RESPONSE', 'POS API returned invalid JSON or an unsafe fixed-point value.', requestId, null);
      }
    }
  }

  private retryDelay(attempt: number) {
    return Math.round(Math.random() * Math.min(this.maxRetryDelayMs, 250 * 2 ** attempt));
  }
}

function pathSegment(id: string) {
  if (!id || id === '.' || id === '..' || id.includes('/')) throw new TypeError('Invalid POS resource ID.');
  return encodeURIComponent(id);
}

function boundedInteger(value: number, min: number, max: number) {
  if (!Number.isSafeInteger(value) || value < min || value > max) {
    throw new RangeError('Configuration or query parameter is outside its valid range.');
  }
  return value;
}

function parseRetryAfter(value: string | null) {
  if (value === null) return null;
  const milliseconds = /^\d+$/.test(value) ? Number(value) * 1_000 : Date.parse(value) - Date.now();
  return Number.isFinite(milliseconds) ? Math.max(milliseconds, 0) : null;
}

function delay(milliseconds: number) {
  return new Promise<void>((resolve) => setTimeout(resolve, milliseconds));
}


function cursorQuery(before?: string): string {
  return before === undefined ? '' : '?' + new URLSearchParams({ before }).toString();
}
