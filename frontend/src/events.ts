// Una sola conexión SSE (/api/events) compartida por toda la interfaz (OAI-S1404).
//
// El hub sirve HTTP/1.1 y el navegador permite ~6 conexiones por servidor: con un EventSource por
// componente las peticiones normales quedaban en cola. Aquí hay una conexión, reconexión con backoff
// y aviso a quien lo pida para recargar datos que pudieron perderse mientras estaba desconectada.

type Handler = (e: MessageEvent) => void;

const handlers = new Map<string, Set<Handler>>();
const reconnectListeners = new Set<() => void>();
let source: EventSource | null = null;
let retryMs = 1000;
let retryTimer: ReturnType<typeof setTimeout> | null = null;
let hasConnectedOnce = false;

function dispatch(e: Event) {
  handlers.get(e.type)?.forEach(h => {
    try {
      h(e as MessageEvent);
    } catch (err) {
      console.error(`SSE handler error (${e.type}):`, err);
    }
  });
}

function connect() {
  if (source || typeof EventSource === 'undefined') return;
  const es = new EventSource('/api/events');
  source = es;
  for (const type of handlers.keys()) es.addEventListener(type, dispatch);
  es.onopen = () => {
    retryMs = 1000;
    if (hasConnectedOnce) reconnectListeners.forEach(cb => cb());
    hasConnectedOnce = true;
  };
  es.onerror = () => {
    // En errores de red el navegador reintenta solo (CONNECTING). Si la cierra (CLOSED), reintentamos nosotros.
    if (es.readyState === EventSource.CLOSED) {
      es.close();
      source = null;
      if (retryTimer) clearTimeout(retryTimer);
      retryTimer = setTimeout(connect, retryMs);
      retryMs = Math.min(retryMs * 2, 30_000);
    }
  };
}

/** Escucha un tipo de evento. Devuelve la función para dejar de escuchar. */
export function onEvent(type: string, handler: Handler): () => void {
  if (!handlers.has(type)) {
    handlers.set(type, new Set());
    source?.addEventListener(type, dispatch);
  }
  handlers.get(type)!.add(handler);
  connect();
  return () => handlers.get(type)?.delete(handler);
}

/** Se llama cada vez que la conexión se recupera tras un corte (para recargar datos). */
export function onReconnect(cb: () => void): () => void {
  reconnectListeners.add(cb);
  return () => reconnectListeners.delete(cb);
}

/** Igual que `new EventSource('/api/events')`, pero sobre la conexión compartida. */
export function subscribe() {
  const offs: Array<() => void> = [];
  return {
    addEventListener(type: string, handler: Handler) {
      offs.push(onEvent(type, handler));
    },
    close() {
      offs.splice(0).forEach(off => off());
    },
  };
}
