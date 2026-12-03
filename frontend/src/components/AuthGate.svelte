<script lang="ts">
  // Pantallas de acceso: primer arranque (crear el administrador), inicio de sesión y cambio de
  // contraseña obligatorio. Usa las variables de tema, así que respeta el tema elegido.
  import type { AuthStatus } from '../auth.svelte';
  import { apiError, passwordIsValid } from '../auth.svelte';
  import PasswordRules from './PasswordRules.svelte';

  interface Props {
    status: AuthStatus;
  }
  let { status }: Props = $props();

  type Mode = 'setup' | 'login' | 'change' | 'install-token' | 'recover';
  let mode = $state<Mode>(
    status.authenticated && status.user?.must_change_password
      ? 'change'
      : status.setup_required
        ? 'setup'
        : 'login'
  );

  let username = $state('');
  let displayName = $state('');
  let email = $state('');
  let password = $state('');
  let password2 = $state('');
  let currentPassword = $state('');
  let setupCode = $state('');
  let installToken = $state('');
  let recoveryCode = $state('');
  let error = $state<string | null>(null);
  let submitting = $state(false);

  const inputClass =
    'w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-sm text-[var(--text-primary)] focus:outline-none focus:border-indigo-500';
  const labelClass = 'block text-xs font-semibold text-[var(--text-secondary)] mb-1';

  function newPasswordError(): string | null {
    if (!passwordIsValid(password)) return 'La contraseña no cumple todos los requisitos.';
    if (password !== password2) return 'Las contraseñas no coinciden.';
    return null;
  }

  async function post(url: string, body: unknown): Promise<Response> {
    return fetch(url, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
  }

  async function submit(e: Event) {
    e.preventDefault();
    error = null;
    if (mode === 'setup' || mode === 'change' || mode === 'recover') {
      const pe = newPasswordError();
      if (pe) {
        error = pe;
        return;
      }
    }
    submitting = true;
    try {
      let res: Response;
      if (mode === 'setup') {
        res = await post('/api/auth/setup', {
          username,
          display_name: displayName,
          email: email || null,
          password,
          setup_code: setupCode || null,
        });
      } else if (mode === 'login') {
        res = await post('/api/auth/login', { username, password });
      } else if (mode === 'recover') {
        res = await post('/api/auth/recover', { username, code: recoveryCode, new_password: password });
      } else if (mode === 'change') {
        res = await post('/api/auth/password', { current_password: currentPassword, new_password: password });
      } else {
        res = await post('/api/auth/session', { token: installToken.trim() });
      }
      if (res.ok) {
        window.location.reload();
        return;
      }
      error = await apiError(res, `Error ${res.status}`);
    } catch {
      error = 'No se pudo conectar con el hub.';
    } finally {
      submitting = false;
    }
  }

  const titles: Record<Mode, string> = {
    setup: 'Crea la cuenta de administrador',
    login: 'Inicia sesión',
    change: 'Cambia tu contraseña',
    'install-token': 'Acceso con token de instalación',
    recover: 'Recupera tu contraseña',
  };
</script>

<div class="min-h-screen flex items-center justify-center bg-[var(--bg-app)] px-4 py-10">
  <form
    onsubmit={submit}
    class="w-full max-w-sm p-6 rounded-2xl bg-[var(--bg-card)] border border-[var(--border-subtle)] space-y-4 shadow-xl"
  >
    <div>
      <p class="text-xs font-bold tracking-widest uppercase text-indigo-400">OrqestrAI</p>
      <h1 class="text-lg font-bold text-[var(--text-primary)] mt-1">{titles[mode]}</h1>
      {#if mode === 'setup'}
        <p class="text-xs text-[var(--text-muted)] mt-1">
          Es la primera vez que se usa este hub. Esta cuenta podrá invitar al resto del equipo.
          {#if !status.setup_needs_code && status.via === 'install_token'}
            Se vinculará a tu identidad actual, así que conservas todo tu historial.
          {/if}
        </p>
      {:else if mode === 'recover'}
        <p class="text-xs text-[var(--text-muted)] mt-1">Usa uno de tus códigos de recuperación. Cada código sirve una sola vez.</p>
      {:else if mode === 'change'}
        <p class="text-xs text-[var(--text-muted)] mt-1">Tu contraseña es temporal o ya no cumple los requisitos. Elige una nueva para continuar.</p>
      {:else if mode === 'install-token'}
        <p class="text-xs text-[var(--text-muted)] mt-1">
          Es el valor de <code class="font-mono">ORQESTRAI_API_TOKEN</code> configurado en el servidor. Da acceso de administrador.
        </p>
      {/if}
    </div>

    {#if mode === 'setup'}
      <div>
        <label class={labelClass} for="auth-name">Tu nombre</label>
        <input id="auth-name" class={inputClass} bind:value={displayName} autocomplete="name" required />
      </div>
      <div>
        <label class={labelClass} for="auth-email">Email (opcional)</label>
        <input id="auth-email" type="email" class={inputClass} bind:value={email} autocomplete="email" />
      </div>
    {/if}

    {#if mode === 'setup' || mode === 'login' || mode === 'recover'}
      <div>
        <label class={labelClass} for="auth-user">Usuario</label>
        <input id="auth-user" class={inputClass} bind:value={username} autocomplete="username" autocapitalize="none" required />
      </div>
    {/if}

    {#if mode === 'recover'}
      <div>
        <label class={labelClass} for="auth-code-rec">Código de recuperación</label>
        <input id="auth-code-rec" class="{inputClass} font-mono uppercase" bind:value={recoveryCode} placeholder="XXXX-XXXX" autocomplete="one-time-code" required />
      </div>
    {/if}

    {#if mode === 'change'}
      <div>
        <label class={labelClass} for="auth-current">Contraseña actual</label>
        <input id="auth-current" type="password" class={inputClass} bind:value={currentPassword} autocomplete="current-password" required />
      </div>
    {/if}

    {#if mode === 'install-token'}
      <div>
        <label class={labelClass} for="auth-token">Token de instalación</label>
        <input id="auth-token" type="password" class="{inputClass} font-mono" bind:value={installToken} required />
      </div>
    {:else}
      <div>
        <label class={labelClass} for="auth-pass">{mode === 'login' ? 'Contraseña' : 'Nueva contraseña'}</label>
        <input
          id="auth-pass"
          type="password"
          class={inputClass}
          bind:value={password}
          autocomplete={mode === 'login' ? 'current-password' : 'new-password'}
          required
        />
        {#if mode !== 'login'}
          <PasswordRules {password} />
        {/if}
      </div>
      {#if mode !== 'login'}
        <div>
          <label class={labelClass} for="auth-pass2">Repite la contraseña</label>
          <input id="auth-pass2" type="password" class={inputClass} bind:value={password2} autocomplete="new-password" required />
        </div>
      {/if}
    {/if}

    {#if mode === 'setup' && status.setup_needs_code}
      <div>
        <label class={labelClass} for="auth-code">Código de primer arranque</label>
        <input id="auth-code" class="{inputClass} font-mono uppercase" bind:value={setupCode} autocomplete="off" required />
        <p class="text-[10px] text-[var(--text-muted)] mt-1">
          Aparece en el log del hub al arrancar. También vale el token de instalación.
        </p>
      </div>
    {/if}

    {#if error}
      <p class="text-xs text-red-400" role="alert">{error}</p>
    {/if}

    <button
      type="submit"
      disabled={submitting}
      class="w-full py-2 rounded-lg bg-indigo-600 hover:bg-indigo-500 disabled:opacity-50 text-sm font-semibold text-white"
    >
      {#if submitting}Un momento…{:else if mode === 'recover'}Cambiar contraseña y entrar{:else if mode === 'setup'}Crear cuenta y entrar{:else if mode === 'change'}Guardar y continuar{:else}Entrar{/if}
    </button>

    {#if mode === 'login' && status.install_token_enabled}
      <button type="button" class="w-full text-[11px] text-[var(--text-muted)] hover:text-[var(--text-primary)]" onclick={() => { mode = 'install-token'; error = null; }}>
        Entrar con el token de instalación
      </button>
    {:else if mode === 'install-token'}
      <button type="button" class="w-full text-[11px] text-[var(--text-muted)] hover:text-[var(--text-primary)]" onclick={() => { mode = 'login'; error = null; }}>
        Volver al inicio de sesión
      </button>
    {:else if mode === 'change'}
      <button
        type="button"
        class="w-full text-[11px] text-[var(--text-muted)] hover:text-[var(--text-primary)]"
        onclick={() => fetch('/api/auth/logout', { method: 'POST' }).finally(() => window.location.reload())}
      >
        Cerrar sesión
      </button>
    {/if}
    {#if mode === 'login'}
      <button type="button" class="w-full text-[11px] text-[var(--text-muted)] hover:text-[var(--text-primary)]" onclick={() => { mode = 'recover'; error = null; password = ''; }}>
        ¿Olvidaste la contraseña? Usa un código de recuperación
      </button>
      <p class="text-[10px] text-center text-[var(--text-muted)]">Si no tienes códigos, pide a un administrador que la restablezca.</p>
    {:else if mode === 'recover'}
      <button type="button" class="w-full text-[11px] text-[var(--text-muted)] hover:text-[var(--text-primary)]" onclick={() => { mode = 'login'; error = null; password = ''; }}>
        Volver al inicio de sesión
      </button>
    {/if}
  </form>
</div>
