<script lang="ts">
  // Cuenta del usuario: contraseña, tokens de API y (solo admin) gestión de usuarios.
  import { onMount } from 'svelte';
  import { X, Copy, Check, KeyRound, Users, Lock, LifeBuoy, Download } from 'lucide-svelte';
  import { auth, can, apiError, ROLE_LABELS, passwordIsValid } from '../auth.svelte';
  import PasswordRules from './PasswordRules.svelte';

  interface Props {
    initialTab?: Tab;
    onClose: () => void;
  }
  type Tab = 'password' | 'recovery' | 'tokens' | 'users';
  let { initialTab = 'password', onClose }: Props = $props();
  let tab = $state<Tab>(initialTab);

  const isPerson = auth.status?.via === 'session';
  const isAdmin = can('admin');

  const inputClass =
    'w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-indigo-500';
  const btn = 'px-3 py-1.5 rounded-lg text-xs font-semibold';
  const btnPrimary = `${btn} bg-indigo-600 hover:bg-indigo-500 text-white disabled:opacity-50`;
  const btnGhost = `${btn} border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]`;

  let message = $state<{ ok: boolean; text: string } | null>(null);
  function flash(ok: boolean, text: string) {
    message = { ok, text };
  }

  async function send(method: string, url: string, body?: unknown): Promise<Response> {
    return fetch(url, {
      method,
      headers: body ? { 'Content-Type': 'application/json' } : undefined,
      body: body ? JSON.stringify(body) : undefined,
    });
  }

  // ── contraseña
  let currentPw = $state('');
  let newPw = $state('');
  let newPw2 = $state('');
  async function changePassword(e: Event) {
    e.preventDefault();
    if (!passwordIsValid(newPw)) return flash(false, 'La nueva contraseña no cumple todos los requisitos.');
    if (newPw !== newPw2) return flash(false, 'Las contraseñas no coinciden.');
    const res = await send('POST', '/api/auth/password', { current_password: currentPw, new_password: newPw });
    if (res.ok) {
      currentPw = newPw = newPw2 = '';
      flash(true, 'Contraseña cambiada. Tus otras sesiones se cerraron.');
    } else flash(false, await apiError(res));
  }

  // ── códigos de recuperación
  let remainingCodes = $state<number | null>(null);
  let codesPw = $state('');
  let newCodes = $state<string[] | null>(null);
  async function loadCodes() {
    const res = await fetch('/api/auth/recovery-codes');
    if (res.ok) remainingCodes = (await res.json()).remaining;
  }
  async function regenerateCodes(e: Event) {
    e.preventDefault();
    const res = await send('POST', '/api/auth/recovery-codes', { current_password: codesPw });
    if (res.ok) {
      newCodes = (await res.json()).codes;
      codesPw = '';
      copied = false;
      await loadCodes();
    } else flash(false, await apiError(res));
  }
  function downloadCodes() {
    if (!newCodes) return;
    const text = `Códigos de recuperación de OrqestrAI (${auth.status?.user?.name ?? ''})\nCada código sirve una sola vez.\n\n${newCodes.join('\n')}\n`;
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([text], { type: 'text/plain' }));
    a.download = 'orqestrai-codigos-recuperacion.txt';
    a.click();
    URL.revokeObjectURL(a.href);
  }

  // ── tokens
  interface ApiToken { id: string; name: string; token_prefix: string; created_at: string; last_used_at: string | null; revoked_at: string | null; }
  let tokens = $state<ApiToken[]>([]);
  let tokenName = $state('');
  let newToken = $state<string | null>(null);
  let copied = $state(false);
  async function loadTokens() {
    const res = await fetch('/api/auth/tokens');
    if (res.ok) tokens = await res.json();
  }
  async function createToken(e: Event) {
    e.preventDefault();
    const res = await send('POST', '/api/auth/tokens', { name: tokenName });
    if (res.ok) {
      newToken = (await res.json()).token;
      tokenName = '';
      copied = false;
      await loadTokens();
    } else flash(false, await apiError(res));
  }
  async function revokeToken(t: ApiToken) {
    const res = await send('DELETE', `/api/auth/tokens/${t.id}`);
    if (res.ok) await loadTokens();
    else flash(false, await apiError(res));
  }
  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
    } catch {
      copied = false;
    }
  }

  // ── usuarios
  interface User { id: string; username: string; display_name: string; email: string | null; role: string; is_active: boolean; must_change_password: boolean; last_login_at: string | null; }
  let users = $state<User[]>([]);
  let nu = $state({ username: '', display_name: '', email: '', role: 'member' });
  let tempPassword = $state<{ who: string; pw: string } | null>(null);
  async function loadUsers() {
    const res = await fetch('/api/users');
    if (res.ok) users = await res.json();
  }
  async function createUser(e: Event) {
    e.preventDefault();
    const res = await send('POST', '/api/users', { ...nu, email: nu.email || null });
    if (res.ok) {
      const j = await res.json();
      tempPassword = { who: j.user.username, pw: j.temporary_password };
      copied = false;
      nu = { username: '', display_name: '', email: '', role: 'member' };
      await loadUsers();
    } else flash(false, await apiError(res));
  }
  async function updateUser(u: User, patch: Partial<{ role: string; is_active: boolean }>) {
    const res = await send('PATCH', `/api/users/${u.id}`, patch);
    if (res.ok) await loadUsers();
    else {
      flash(false, await apiError(res));
      await loadUsers();
    }
  }
  async function resetPassword(u: User) {
    const res = await send('POST', `/api/users/${u.id}/reset-password`);
    if (res.ok) {
      tempPassword = { who: u.username, pw: (await res.json()).temporary_password };
      copied = false;
    } else flash(false, await apiError(res));
  }

  function fmt(d: string | null) {
    return d ? new Date(d).toLocaleString() : '—';
  }

  onMount(() => {
    if (isPerson) {
      loadTokens();
      loadCodes();
    }
    if (isAdmin) loadUsers();
  });

  $effect(() => {
    tab;
    message = null;
  });
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onClose()} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="fixed inset-0 z-50 bg-black/60 flex items-start sm:items-center justify-center p-4 overflow-y-auto" onclick={(e) => e.target === e.currentTarget && onClose()}>
  <div class="w-full max-w-2xl rounded-2xl bg-[var(--bg-card)] border border-[var(--border-subtle)] shadow-2xl" role="dialog" aria-modal="true" aria-label="Cuenta">
    <div class="flex items-center justify-between px-5 py-4 border-b border-[var(--border-subtle)]">
      <div>
        <h2 class="text-sm font-bold text-[var(--text-primary)]">{auth.status?.user?.name ?? 'Cuenta'}</h2>
        <p class="text-[11px] text-[var(--text-muted)]">{ROLE_LABELS[auth.status?.user?.role ?? ''] ?? ''}</p>
      </div>
      <button class="p-1.5 rounded-lg text-[var(--text-muted)] hover:text-[var(--text-primary)]" onclick={onClose} aria-label="Cerrar"><X size={16} /></button>
    </div>

    <div class="flex gap-1 px-5 pt-3 border-b border-[var(--border-subtle)] text-xs">
      {#each [['password', 'Contraseña', Lock], ['recovery', 'Recuperación', LifeBuoy], ['tokens', 'Tokens de API', KeyRound], ...(isAdmin ? [['users', 'Usuarios', Users]] : [])] as [id, label, Icon] (id)}
        <button
          class="flex items-center gap-1.5 px-3 py-2 -mb-px border-b-2 {tab === id ? 'border-indigo-500 text-[var(--text-primary)] font-semibold' : 'border-transparent text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
          onclick={() => (tab = id as Tab)}
        >
          <Icon size={13} />{label}
        </button>
      {/each}
    </div>

    <div class="p-5 space-y-4 text-xs">
      {#if message}
        <p class="rounded-lg px-3 py-2 {message.ok ? 'bg-emerald-500/10 text-emerald-400' : 'bg-red-500/10 text-red-400'}" role="status">{message.text}</p>
      {/if}

      {#if tab === 'password'}
        {#if !isPerson}
          <p class="text-[var(--text-muted)]">Has entrado con el token de instalación, que no tiene contraseña. Inicia sesión con tu usuario para cambiarla.</p>
        {:else}
          <form class="space-y-3 max-w-sm" onsubmit={changePassword}>
            <input class={inputClass} type="password" placeholder="Contraseña actual" bind:value={currentPw} autocomplete="current-password" required />
            <div>
              <input class={inputClass} type="password" placeholder="Nueva contraseña" bind:value={newPw} autocomplete="new-password" required />
              <PasswordRules password={newPw} />
            </div>
            <input class={inputClass} type="password" placeholder="Repite la nueva contraseña" bind:value={newPw2} autocomplete="new-password" required />
            <button class={btnPrimary} type="submit">Cambiar contraseña</button>
          </form>
        {/if}
      {:else if tab === 'recovery'}
        <p class="text-[var(--text-muted)]">
          Si olvidas la contraseña, en la pantalla de acceso pulsa «¿Olvidaste la contraseña?» y usa uno de estos códigos. Cada uno sirve una sola vez.
          Guárdalos en tu gestor de contraseñas o impresos, no junto al equipo.
        </p>
        {#if !isPerson}
          <p class="text-[var(--text-muted)]">Inicia sesión con tu usuario para generar tus códigos.</p>
        {:else}
          <p class="font-semibold {remainingCodes === 0 ? 'text-amber-300' : 'text-[var(--text-primary)]'}">
            {#if remainingCodes === null}…{:else if remainingCodes === 0}No tienes códigos de recuperación. Genera unos.{:else}Te quedan {remainingCodes} códigos sin usar.{/if}
          </p>
          {#if newCodes}
            <div class="rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 space-y-2">
              <p class="font-semibold text-amber-300">Guárdalos ahora: no se volverán a mostrar. Los anteriores ya no valen.</p>
              <div class="grid grid-cols-2 gap-1 font-mono text-[var(--text-primary)]">
                {#each newCodes as c (c)}<span>{c}</span>{/each}
              </div>
              <div class="flex gap-2">
                <button class={btnGhost} onclick={() => copy(newCodes!.join('\n'))}>{#if copied}<Check size={13} />{:else}<Copy size={13} />{/if}</button>
                <button class="{btnGhost} flex items-center gap-1" onclick={downloadCodes}><Download size={13} />Descargar .txt</button>
              </div>
            </div>
          {/if}
          <form class="flex gap-2 max-w-md" onsubmit={regenerateCodes}>
            <input class={inputClass} type="password" placeholder="Tu contraseña actual" bind:value={codesPw} autocomplete="current-password" required />
            <button class="{btnPrimary} whitespace-nowrap" type="submit">{remainingCodes ? 'Generar nuevos' : 'Generar códigos'}</button>
          </form>
        {/if}
      {:else if tab === 'tokens'}
        <p class="text-[var(--text-muted)]">
          Para scripts, CI o clientes MCP por HTTP: <code class="font-mono">Authorization: Bearer &lt;token&gt;</code>. Actúan con tu identidad y tu rol.
          Los agentes conectados por MCP stdio no los necesitan.
        </p>
        {#if !isPerson}
          <p class="text-[var(--text-muted)]">Inicia sesión con tu usuario para gestionar tus tokens.</p>
        {:else}
          {#if newToken}
            <div class="rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 space-y-2">
              <p class="font-semibold text-amber-300">Cópialo ahora: no se volverá a mostrar.</p>
              <div class="flex gap-2 items-center">
                <code class="flex-1 font-mono break-all text-[var(--text-primary)]">{newToken}</code>
                <button class={btnGhost} onclick={() => copy(newToken!)}>{#if copied}<Check size={13} />{:else}<Copy size={13} />{/if}</button>
              </div>
            </div>
          {/if}
          <form class="flex gap-2 max-w-md" onsubmit={createToken}>
            <input class={inputClass} placeholder="Nombre (p. ej. CI de GitHub)" bind:value={tokenName} required maxlength="60" />
            <button class={btnPrimary} type="submit">Crear</button>
          </form>
          <div class="divide-y divide-[var(--border-subtle)] border border-[var(--border-subtle)] rounded-lg">
            {#each tokens as t (t.id)}
              <div class="flex items-center gap-3 px-3 py-2 {t.revoked_at ? 'opacity-50' : ''}">
                <div class="flex-1 min-w-0">
                  <p class="font-semibold text-[var(--text-primary)] truncate">{t.name}</p>
                  <p class="text-[10px] text-[var(--text-muted)] font-mono">{t.token_prefix}… · creado {fmt(t.created_at)} · último uso {fmt(t.last_used_at)}</p>
                </div>
                {#if t.revoked_at}
                  <span class="text-[10px] text-[var(--text-muted)]">Revocado</span>
                {:else}
                  <button class="{btnGhost} hover:!text-red-400" onclick={() => revokeToken(t)}>Revocar</button>
                {/if}
              </div>
            {:else}
              <p class="px-3 py-3 text-[var(--text-muted)]">No tienes tokens.</p>
            {/each}
          </div>
        {/if}
      {:else if tab === 'users' && isAdmin}
        {#if tempPassword}
          <div class="rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 space-y-2">
            <p class="font-semibold text-amber-300">Contraseña temporal de {tempPassword.who}. Dásela por un canal seguro: no se volverá a mostrar y tendrá que cambiarla al entrar.</p>
            <div class="flex gap-2 items-center">
              <code class="flex-1 font-mono text-[var(--text-primary)]">{tempPassword.pw}</code>
              <button class={btnGhost} onclick={() => copy(tempPassword!.pw)}>{#if copied}<Check size={13} />{:else}<Copy size={13} />{/if}</button>
            </div>
          </div>
        {/if}
        <form class="grid grid-cols-1 sm:grid-cols-5 gap-2" onsubmit={createUser}>
          <input class={inputClass} placeholder="Usuario" bind:value={nu.username} required autocapitalize="none" />
          <input class="{inputClass} sm:col-span-2" placeholder="Nombre visible" bind:value={nu.display_name} required />
          <select class={inputClass} bind:value={nu.role}>
            {#each Object.entries(ROLE_LABELS) as [value, label] (value)}<option {value}>{label}</option>{/each}
          </select>
          <button class={btnPrimary} type="submit">Invitar</button>
        </form>
        <div class="divide-y divide-[var(--border-subtle)] border border-[var(--border-subtle)] rounded-lg">
          {#each users as u (u.id)}
            <div class="flex flex-wrap items-center gap-2 px-3 py-2 {u.is_active ? '' : 'opacity-50'}">
              <div class="flex-1 min-w-[10rem]">
                <p class="font-semibold text-[var(--text-primary)]">{u.display_name} <span class="font-normal text-[var(--text-muted)]">@{u.username}</span></p>
                <p class="text-[10px] text-[var(--text-muted)]">
                  Último acceso {fmt(u.last_login_at)}{u.must_change_password ? ' · contraseña temporal' : ''}{u.id === auth.status?.user?.id ? ' · tú' : ''}
                </p>
              </div>
              <select class="{inputClass} !w-36" value={u.role} onchange={(e) => updateUser(u, { role: (e.currentTarget as HTMLSelectElement).value })}>
                {#each Object.entries(ROLE_LABELS) as [value, label] (value)}<option {value}>{label}</option>{/each}
              </select>
              <button class={btnGhost} onclick={() => resetPassword(u)}>Restablecer contraseña</button>
              <button class={btnGhost} onclick={() => updateUser(u, { is_active: !u.is_active })}>{u.is_active ? 'Desactivar' : 'Reactivar'}</button>
            </div>
          {/each}
        </div>
        <p class="text-[10px] text-[var(--text-muted)]">
          Lector: solo consulta. Miembro: trabaja el backlog. Product Owner: además gobierna (invariantes, sprints, Sprint Review, aceptar historias).
          Administrador: además proyectos, repositorios, agentes, runner y usuarios. Desactivar cierra sus sesiones y revoca sus tokens.
        </p>
      {/if}
    </div>
  </div>
</div>
