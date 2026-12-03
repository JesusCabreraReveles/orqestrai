// Estado de autenticación de la UI y manejo global de sesión caducada.

export interface AuthUser {
  id: string;
  name: string;
  role: 'admin' | 'product_owner' | 'member' | 'viewer' | string;
  must_change_password: boolean;
}

export interface AuthStatus {
  authenticated: boolean;
  users_exist: boolean;
  setup_required: boolean;
  setup_needs_code: boolean;
  install_token_enabled: boolean;
  via: 'session' | 'api_token' | 'install_token' | 'open' | null;
  user: AuthUser | null;
}

export const ROLE_LABELS: Record<string, string> = {
  admin: 'Administrador',
  product_owner: 'Product Owner',
  member: 'Miembro',
  viewer: 'Lector',
};

const ROLE_RANK: Record<string, number> = { viewer: 0, member: 1, product_owner: 2, admin: 3 };

export const auth = $state<{ status: AuthStatus | null }>({ status: null });

export async function loadAuthStatus(): Promise<AuthStatus | null> {
  try {
    const res = await fetch('/api/auth/status');
    if (!res.ok) return null;
    auth.status = (await res.json()) as AuthStatus;
    return auth.status;
  } catch {
    return null;
  }
}

/** ¿El usuario actual tiene al menos este rol? (fuera del modo multiusuario, sí). */
export function can(minRole: keyof typeof ROLE_RANK): boolean {
  const role = auth.status?.user?.role ?? 'admin';
  return (ROLE_RANK[role] ?? 0) >= ROLE_RANK[minRole];
}

/** ¿Hay una persona con sesión iniciada (multiusuario activo)? */
export function isPersonSession(): boolean {
  return auth.status?.via === 'session';
}

export async function logout(): Promise<void> {
  try {
    await fetch('/api/auth/logout', { method: 'POST' });
  } finally {
    window.location.reload();
  }
}

/** Mensaje legible de un error JSON de la API. */
export async function apiError(res: Response, fallback = 'No se pudo completar la acción.'): Promise<string> {
  try {
    const j = await res.json();
    return j.message || j.error || fallback;
  } catch {
    return fallback;
  }
}

/**
 * Si la sesión caduca (401) o el servidor exige cambiar la contraseña, se recarga la página para
 * mostrar la pantalla de acceso. Un 403 por rol insuficiente se avisa sin recargar.
 */
export function installAuthInterceptor(): void {
  const original = window.fetch.bind(window);
  let reloading = false;
  window.fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
    const res = await original(input, init);
    const url = typeof input === 'string' ? input : input instanceof URL ? input.pathname : input.url;
    const isApi = url.startsWith('/api/') && !url.startsWith('/api/auth/');
    if (isApi && !reloading) {
      if (res.status === 401) {
        reloading = true;
        window.location.reload();
      } else if (res.status === 403) {
        const body = await res.clone().json().catch(() => null);
        if (body?.error === 'password_change_required') {
          reloading = true;
          window.location.reload();
        } else if (body?.error === 'forbidden') {
          window.dispatchEvent(new CustomEvent('orqestrai:forbidden', { detail: body.message }));
        }
      }
    }
    return res;
  };
}

/** Reglas de contraseña (las mismas que valida el servidor). */
export function passwordChecks(pw: string): { label: string; ok: boolean }[] {
  return [
    { label: 'Al menos 8 caracteres', ok: [...pw].length >= 8 },
    { label: 'Una letra mayúscula', ok: /\p{Lu}/u.test(pw) },
    { label: 'Un número', ok: /[0-9]/.test(pw) },
    { label: 'Un carácter especial (! @ # $ % - _ …)', ok: /[^\p{L}\p{N}\s]/u.test(pw) },
  ];
}

export function passwordIsValid(pw: string): boolean {
  return passwordChecks(pw).every((c) => c.ok);
}

/**
 * Acción de Svelte: oculta el elemento si el usuario no tiene el rol mínimo.
 * Uso: <button use:requires={'product_owner'}>…</button>
 * El servidor aplica los mismos permisos; esto solo evita ofrecer lo que no se puede hacer.
 */
export function requires(node: HTMLElement, minRole: keyof typeof ROLE_RANK) {
  const apply = (role: keyof typeof ROLE_RANK) => {
    if (!can(role)) {
      node.style.display = 'none';
      node.setAttribute('aria-hidden', 'true');
    }
  };
  apply(minRole);
  return { update: apply };
}

/** Avisa (con el mismo aviso que un 403 del servidor) de que el rol no permite una acción. */
export function notAllowed(message: string): void {
  window.dispatchEvent(new CustomEvent('orqestrai:forbidden', { detail: message }));
}
