Architecture patterns

Adapt these shapes. Do not paste them into a project that has no use for them.

Contents
Domain class with a type namespace
Gateway contract and implementation
Observable store
React bridge
Composition root
Extending without editing
When not to use a class
1. Domain class with a type namespace
ts
export namespace Invoice {
  export type Status = 'draft' | 'sent' | 'paid';
  export type Props = Readonly<{ id: string; totalCents: number; status: Status; dueAt: Date }>;
}

export class Invoice {
  readonly #props: Invoice.Props;

  constructor(props: Invoice.Props) {
    this.#props = props;
  }

  get id(): string {
    return this.#props.id;
  }

  isOverdue(now: Date): boolean {
    return this.#props.status === 'sent' && this.#props.dueAt < now;
  }
}

Time, randomness and ids are passed in, so tests need no global mocking. Domain objects are immutable; a change returns a new instance.

2. Gateway contract and implementation
ts
export abstract class InvoiceGateway {
  abstract list(signal: AbortSignal): Promise<readonly Invoice[]>;
}
ts
export class HttpInvoiceGateway extends InvoiceGateway {
  readonly #baseUrl: string;

  constructor(baseUrl: string) {
    super();
    this.#baseUrl = baseUrl;
  }

  override async list(signal: AbortSignal): Promise<readonly Invoice[]> {
    const response = await fetch(`${this.#baseUrl}/invoices`, { signal });
    if (!response.ok) throw new HttpError(response.status);
    const rows = invoiceRowsSchema.parse(await response.json());
    return rows.map((row) => new Invoice(row));
  }
}

invoiceRowsSchema uses the project's validation library. Wire formats never leak past data/. With several gateways sharing request logic, move that logic to an abstract HttpGateway or inject an HttpClient; prefer injection.

3. Observable store
ts
export abstract class Store<TState> {
  #state: TState;
  readonly #listeners = new Set<() => void>();

  protected constructor(initial: TState) {
    this.#state = initial;
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  readonly getSnapshot = (): TState => this.#state;

  protected setState(next: TState): void {
    this.#state = next;
    for (const listener of this.#listeners) listener();
  }
}
ts
export namespace InvoiceListStore {
  export type State =
    | { kind: 'idle' }
    | { kind: 'loading' }
    | { kind: 'failed'; error: Error }
    | { kind: 'ready'; invoices: readonly Invoice[] };
}

export class InvoiceListStore extends Store<InvoiceListStore.State> {
  readonly #gateway: InvoiceGateway;

  constructor(gateway: InvoiceGateway) {
    super({ kind: 'idle' });
    this.#gateway = gateway;
  }

  async load(signal: AbortSignal): Promise<void> {
    this.setState({ kind: 'loading' });
    try {
      const invoices = await this.#gateway.list(signal);
      if (!signal.aborted) this.setState({ kind: 'ready', invoices });
    } catch (error) {
      if (signal.aborted) return;
      this.setState({ kind: 'failed', error: error instanceof Error ? error : new Error(String(error)) });
    }
  }
}

If the project already uses a server-state library (such as TanStack Query) or framework loaders, use that for fetching and caching, with the gateway as the fetch function. Do not build a second cache.

4. React bridge
ts
export function useStore<TState>(store: Store<TState>): TState {
  return useSyncExternalStore(store.subscribe, store.getSnapshot);
}

getSnapshot must return the same reference until state changes. Never mutate state in place. Components switch exhaustively on kind.

5. Composition root
tsx
function createServices(config: AppConfig) {
  const invoices = new HttpInvoiceGateway(config.apiUrl);
  return { invoiceList: new InvoiceListStore(invoices) };
}

type Services = ReturnType<typeof createServices>;
const ServicesContext = createContext<Services | null>(null);

export function ServicesProvider({ config, children }: { config: AppConfig; children: ReactNode }) {
  const [services] = useState(() => createServices(config));
  return <ServicesContext value={services}>{children}</ServicesContext>;
}

export function useServices(): Services {
  const services = use(ServicesContext);
  if (!services) throw new Error('useServices requires ServicesProvider');
  return services;
}

This is React 19 syntax; use .Provider and useContext on 18. In server-rendered apps, never share instances across requests.

6. Extending without editing

When behaviour varies by kind, replace repeated switch statements with one class per kind.

ts
export abstract class ReportExporter {
  abstract readonly extension: string;
  protected abstract serialise(rows: readonly Report.Row[]): string;

  export(rows: readonly Report.Row[]): Report.File {
    if (rows.length === 0) throw new EmptyReportError();
    return { name: `report.${this.extension}`, body: this.serialise(rows) };
  }
}

Adding a format means adding a class and registering it in the composition root. A single switch over a union, with a never check, is fine; do not build a class hierarchy for it.

7. When not to use a class

Stateless transforms are exported functions. Plain records are types. A class with only static members is a module. A class with one method and no state is a function.