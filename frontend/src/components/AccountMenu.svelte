<script lang="ts">
  // Chip del usuario en la cabecera: rol, cuenta y cierre de sesión.
  import { onMount } from 'svelte';
  import { ChevronDown, LogOut, KeyRound, Lock, Users, LifeBuoy } from 'lucide-svelte';
  import { auth, can, logout, ROLE_LABELS } from '../auth.svelte';
  import AccountModal from './AccountModal.svelte';

  let open = $state(false);
  let modalTab = $state<'password' | 'recovery' | 'tokens' | 'users' | null>(null);
  let forbidden = $state<string | null>(null);

  const user = $derived(auth.status?.user);
  const viaInstallToken = $derived(auth.status?.via === 'install_token');
  const initials = $derived(
    (user?.name ?? '?')
      .split(/\s+/)
      .map((w) => w[0])
      .join('')
      .slice(0, 2)
      .toUpperCase()
  );

  onMount(() => {
    // Aviso cuando la API rechaza una acción por rol
    const onForbidden = (e: Event) => {
      forbidden = (e as CustomEvent<string>).detail;
      setTimeout(() => (forbidden = null), 6000);
    };
    window.addEventListener('orqestrai:forbidden', onForbidden);
    return () => window.removeEventListener('orqestrai:forbidden', onForbidden);
  });

  function openTab(t: 'password' | 'recovery' | 'tokens' | 'users') {
    open = false;
    modalTab = t;
  }
</script>

{#if user && auth.status?.via !== 'open'}
  <div class="relative">
    <button
      class="flex items-center gap-2 pl-1 pr-2 py-1 rounded-full border border-[var(--border-subtle)] hover:border-indigo-500/60 text-xs"
      onclick={() => (open = !open)}
      aria-haspopup="menu"
      aria-expanded={open}
      title={viaInstallToken ? 'Acceso con token de instalación' : user.name}
    >
      <span class="w-7 h-7 rounded-full bg-indigo-600/80 text-white flex items-center justify-center text-[11px] font-bold">{initials}</span>
      <span class="hidden xl:flex flex-col items-start leading-tight">
        <span class="font-semibold text-[var(--text-primary)] max-w-[9rem] truncate">{user.name}</span>
        <span class="text-[10px] text-[var(--text-muted)]">{viaInstallToken ? 'Token de instalación' : ROLE_LABELS[user.role] ?? user.role}</span>
      </span>
      <ChevronDown size={12} class="text-[var(--text-muted)]" />
    </button>

    {#if open}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="fixed inset-0 z-40" onclick={() => (open = false)}></div>
      <div class="absolute right-0 mt-2 w-56 z-50 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] shadow-xl py-1 text-xs" role="menu">
        <div class="px-3 py-2 border-b border-[var(--border-subtle)]">
          <p class="font-semibold text-[var(--text-primary)] truncate">{user.name}</p>
          <p class="text-[10px] text-[var(--text-muted)]">{ROLE_LABELS[user.role] ?? user.role}</p>
        </div>
        <button class="w-full flex items-center gap-2 px-3 py-2 text-left text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)]" role="menuitem" onclick={() => openTab('password')}><Lock size={13} />Cambiar contraseña</button>
        <button class="w-full flex items-center gap-2 px-3 py-2 text-left text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)]" role="menuitem" onclick={() => openTab('recovery')}><LifeBuoy size={13} />Códigos de recuperación</button>
        <button class="w-full flex items-center gap-2 px-3 py-2 text-left text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)]" role="menuitem" onclick={() => openTab('tokens')}><KeyRound size={13} />Tokens de API</button>
        {#if can('admin')}
          <button class="w-full flex items-center gap-2 px-3 py-2 text-left text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)]" role="menuitem" onclick={() => openTab('users')}><Users size={13} />Usuarios</button>
        {/if}
        <button class="w-full flex items-center gap-2 px-3 py-2 text-left text-red-400 hover:bg-[var(--bg-subtle)] border-t border-[var(--border-subtle)]" role="menuitem" onclick={logout}><LogOut size={13} />Cerrar sesión</button>
      </div>
    {/if}
  </div>
{/if}

{#if forbidden}
  <div class="fixed bottom-4 right-4 z-[60] max-w-sm rounded-xl bg-[var(--bg-card)] border border-red-500/40 shadow-xl px-4 py-3 text-xs text-red-300" role="alert">
    {forbidden}
  </div>
{/if}

{#if modalTab}
  <AccountModal initialTab={modalTab} onClose={() => (modalTab = null)} />
{/if}
