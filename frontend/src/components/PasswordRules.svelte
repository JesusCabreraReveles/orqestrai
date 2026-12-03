<script lang="ts">
  // Lista de reglas de contraseña que se marca mientras se escribe.
  import { Check, Circle } from 'lucide-svelte';
  import { passwordChecks } from '../auth.svelte';

  let { password }: { password: string } = $props();
  const checks = $derived(passwordChecks(password));
</script>

<ul class="mt-1.5 space-y-0.5 text-[10px]" aria-label="Requisitos de la contraseña">
  {#each checks as c (c.label)}
    <li class="flex items-center gap-1.5 {c.ok ? 'text-emerald-400' : 'text-[var(--text-muted)]'}">
      {#if c.ok}<Check size={11} />{:else}<Circle size={9} />{/if}
      <span>{c.label}</span>
      <span class="sr-only">{c.ok ? 'cumplido' : 'pendiente'}</span>
    </li>
  {/each}
</ul>
