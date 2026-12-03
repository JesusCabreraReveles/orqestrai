<script lang="ts">
  import { subscribe } from '../events';
  import { owner, loadOwner } from '../owner.svelte';
  import { onMount } from 'svelte';
  import {
    Bell,
    Check,
    CheckCheck,
    MessageSquare,
    AlertTriangle,
    ShieldAlert,
    ExternalLink,
    X,
    Sparkles
  } from 'lucide-svelte';

  interface Notification {
    id: string;
    project_id: string;
    recipient_id: string;
    sender_id: string | null;
    sender_name: string | null;
    notification_type: string;
    title: string;
    content: string;
    link_url: string | null;
    is_read: boolean;
    created_at: string | null;
  }

  let notifications = $state<Notification[]>([]);
  let isOpen = $state(false);
  let isLoading = $state(false);

  let unreadCount = $derived(notifications.filter(n => !n.is_read).length);

  async function loadNotifications() {
    isLoading = true;
    try {
      await loadOwner();
      const res = await fetch(`/api/notifications?recipient_id=${encodeURIComponent(owner.id)}&limit=30`);
      if (res.ok) {
        notifications = await res.json();
      }
    } catch (e) {
      console.error('Error fetching notifications:', e);
    } finally {
      isLoading = false;
    }
  }

  async function markAsRead(id: string) {
    notifications = notifications.map(n => n.id === id ? { ...n, is_read: true } : n);
    try {
      await fetch(`/api/notifications/${id}/read`, { method: 'PATCH' });
    } catch {}
  }

  async function markAllAsRead() {
    notifications = notifications.map(n => ({ ...n, is_read: true }));
    try {
      await fetch(`/api/notifications/mark-all-read?recipient_id=${encodeURIComponent(owner.id)}`, { method: 'POST' });
    } catch {}
  }

  function formatTime(dateStr: string | null): string {
    if (!dateStr) return '';
    const date = new Date(dateStr);
    const now = new Date();
    const diffMs = now.getTime() - date.getTime();
    const diffMins = Math.floor(diffMs / 60000);
    const diffHours = Math.floor(diffMins / 60);

    if (diffMins < 1) return 'ahora';
    if (diffMins < 60) return `hace ${diffMins}m`;
    if (diffHours < 24) return `hace ${diffHours}h`;
    return date.toLocaleDateString();
  }

  onMount(() => {
    loadNotifications();

    const sse = subscribe();

    sse.addEventListener('notification_created', (e: MessageEvent) => {
      try {
        const notif: Notification = JSON.parse(e.data).payload;
        if (notif.recipient_id === owner.id) {
          notifications = [notif, ...notifications.filter(n => n.id !== notif.id)];
        }
      } catch {}
    });

    const poll = setInterval(() => {
      if (document.visibilityState === 'visible') {
        loadNotifications();
      }
    }, 5000);

    return () => {
      sse.close();
      clearInterval(poll);
    };
  });
</script>

<div class="relative">
  <button
    onclick={() => {
      isOpen = !isOpen;
      if (isOpen) loadNotifications();
    }}
    class="w-8 h-8 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] flex items-center justify-center text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-colors relative cursor-pointer shrink-0"
    title={unreadCount > 0 ? `${unreadCount} notificaciones sin leer` : 'Notificaciones e Inbox'}
  >
    <Bell size={15} />
    {#if unreadCount > 0}
      <span class="absolute -top-1 -right-1 min-w-[16px] h-4 px-1 rounded-full bg-[var(--accent-cyan)] text-black font-black text-[9px] flex items-center justify-center shadow-xs animate-pulse">
        {unreadCount > 9 ? '9+' : unreadCount}
      </span>
    {/if}
  </button>

  {#if isOpen}
    <div
      class="absolute right-0 top-full mt-2 w-80 sm:w-96 rounded-2xl border border-[var(--border-bright)] bg-[var(--bg-card)] shadow-2xl z-50 overflow-hidden flex flex-col animate-in fade-in zoom-in-95 duration-150"
    >
      <!-- Header -->
      <div class="flex items-center justify-between px-4 py-3 border-b border-[var(--border-subtle)] bg-[var(--bg-subtle)]">
        <div class="flex items-center gap-2">
          <Bell size={14} class="text-[var(--accent-cyan)]" />
          <span class="text-xs font-bold text-[var(--text-primary)]">Inbox del Product Owner</span>
          {#if unreadCount > 0}
            <span class="text-[10px] font-bold px-1.5 py-0.2 rounded-full bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)]">
              {unreadCount} nuevas
            </span>
          {/if}
        </div>

        <div class="flex items-center gap-1.5">
          {#if unreadCount > 0}
            <button
              onclick={markAllAsRead}
              class="text-[11px] font-semibold text-[var(--accent-cyan)] hover:underline flex items-center gap-1 cursor-pointer"
            >
              <CheckCheck size={12} />
              <span>Leídas</span>
            </button>
          {/if}
          <button
            onclick={() => (isOpen = false)}
            class="p-1 text-[var(--text-muted)] hover:text-[var(--text-primary)] rounded cursor-pointer"
          >
            <X size={14} />
          </button>
        </div>
      </div>

      <!-- List -->
      <div class="max-h-[380px] overflow-y-auto divide-y divide-[var(--border-subtle)]">
        {#if notifications.length === 0}
          <div class="py-8 text-center text-xs text-[var(--text-muted)]">
            No tienes notificaciones pendientes
          </div>
        {:else}
          {#each notifications as notif (notif.id)}
            <div
              class="p-3 transition-colors text-left flex items-start gap-2.5 {
                notif.is_read ? 'opacity-70 bg-transparent' : 'bg-[var(--accent-cyan-bg)]/20'
              }"
            >
              <div class="mt-0.5 shrink-0">
                {#if notif.notification_type === 'breaker_tripped'}
                  <div class="w-6 h-6 rounded-full bg-red-500/20 text-red-400 flex items-center justify-center">
                    <ShieldAlert size={13} />
                  </div>
                {:else if notif.notification_type === 'decision_needed'}
                  <div class="w-6 h-6 rounded-full bg-amber-500/20 text-amber-400 flex items-center justify-center">
                    <AlertTriangle size={13} />
                  </div>
                {:else}
                  <div class="w-6 h-6 rounded-full bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] flex items-center justify-center">
                    <MessageSquare size={13} />
                  </div>
                {/if}
              </div>

              <div class="flex-1 min-w-0">
                <div class="flex items-center justify-between gap-1 mb-0.5">
                  <span class="text-xs font-bold text-[var(--text-primary)] truncate">
                    {notif.title}
                  </span>
                  <span class="text-[10px] text-[var(--text-muted)] shrink-0">
                    {formatTime(notif.created_at)}
                  </span>
                </div>
                <p class="text-[11px] text-[var(--text-secondary)] line-clamp-2 leading-relaxed">
                  {notif.content}
                </p>

                {#if !notif.is_read}
                  <div class="mt-1.5 flex justify-end">
                    <button
                      onclick={() => markAsRead(notif.id)}
                      class="text-[10px] font-semibold text-[var(--accent-cyan)] hover:underline flex items-center gap-1 cursor-pointer"
                    >
                      <Check size={11} /> Marcar como leída
                    </button>
                  </div>
                {/if}
              </div>
            </div>
          {/each}
        {/if}
      </div>

    </div>
  {/if}
</div>
