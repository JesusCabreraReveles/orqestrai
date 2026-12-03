<script lang="ts">
  import { Zap, AlertTriangle, TrendingUp, DollarSign, Layers, Activity, CheckCircle2 } from 'lucide-svelte';

  interface Props {
    capacitySp?: number;
    committedSp?: number;
    completedSp?: number;
    estimatedTokens?: number;
    consumedTokens?: number;
    maxTokensBudget?: number;
    estimatedCostUsd?: number;
    consumedCostUsd?: number;
    velocitySp?: number;
    blockedCount?: number;
  }

  let {
    capacitySp = 30,
    committedSp = 0,
    completedSp = 0,
    estimatedTokens = 0,
    consumedTokens = 0,
    maxTokensBudget = 250000,
    estimatedCostUsd = 0,
    consumedCostUsd = 0,
    velocitySp = 20,
    blockedCount = 0,
  }: Props = $props();

  function formatTokens(tokens: number): string {
    if (!tokens || tokens === 0) return '0';
    if (tokens >= 1_000_000) {
      const val = tokens / 1_000_000;
      return val % 1 === 0 ? `${val}M` : `${val.toFixed(2).replace(/\.?0+$/, '')}M`;
    }
    if (tokens >= 1_000) {
      const val = tokens / 1_000;
      return val % 1 === 0 ? `${val}k` : `${val.toFixed(1).replace(/\.?0+$/, '')}k`;
    }
    return tokens.toLocaleString();
  }

  const spRatio = $derived(capacitySp > 0 ? Math.round((committedSp / capacitySp) * 100) : 0);
  const isOverCapacity = $derived(committedSp > capacitySp && capacitySp > 0);
  const completedProgress = $derived(committedSp > 0 ? Math.min(100, Math.round((completedSp / committedSp) * 100)) : 0);
  
  const tokenTarget = $derived(estimatedTokens > 0 ? estimatedTokens : (maxTokensBudget > 0 ? maxTokensBudget : 1));
  const tokenConsumptionPercent = $derived(tokenTarget > 0 ? Math.min(100, Math.round((consumedTokens / tokenTarget) * 100)) : 0);
  const isTokenOverBudget = $derived(consumedTokens > tokenTarget && tokenTarget > 0);

  const costProgress = $derived(estimatedCostUsd > 0 ? Math.min(100, Math.round((consumedCostUsd / estimatedCostUsd) * 100)) : 0);
</script>

<div class="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-6 gap-2.5 select-none">
  <!-- 1. Sprint Capacity (con detección de sobrecapacidad) -->
  <div class="p-3 rounded-xl bg-[var(--bg-card)] border {isOverCapacity ? 'border-rose-500/40 bg-rose-500/5' : 'border-[var(--border-subtle)]'} shadow-[var(--card-shadow)] flex items-center justify-between">
    <div>
      <div class="flex items-center gap-1.5 text-[11px] font-semibold {isOverCapacity ? 'text-rose-500' : 'text-[var(--text-muted)]'} mb-0.5">
        <Layers size={13} class={isOverCapacity ? 'text-rose-500' : 'text-[var(--accent-cyan)]'} />
        <span>Sprint Capacity</span>
      </div>
      <div class="text-base font-bold text-[var(--text-primary)]">{capacitySp} <span class="text-xs font-normal text-[var(--text-muted)]">SP</span></div>
      <div class="text-[10px] mt-0.5 {isOverCapacity ? 'text-rose-500 font-bold' : 'text-[var(--text-muted)]'}">
        {#if isOverCapacity}
          +{committedSp - capacitySp} SP sobrecapacidad
        {:else}
          Comprometido: {committedSp} SP
        {/if}
      </div>
    </div>
    <div class="w-9 h-9 rounded-full border-2 {isOverCapacity ? 'border-rose-500 bg-rose-500/10 text-rose-500' : 'border-[var(--border-subtle)] text-[var(--text-primary)]'} flex items-center justify-center font-bold text-[11px]">
      {spRatio}%
    </div>
  </div>

  <!-- 2. Story Points Completados -->
  <div class="p-3 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] shadow-[var(--card-shadow)]">
    <div class="flex items-center gap-1.5 text-[11px] font-semibold text-[var(--text-muted)] mb-0.5">
      <Zap size={13} class="text-emerald-500" />
      <span>Story Points Done</span>
    </div>
    <div class="text-base font-bold text-[var(--text-primary)]">{completedSp} <span class="text-xs font-normal text-[var(--text-muted)]">/ {committedSp} SP</span></div>
    <div class="w-full bg-[var(--bg-subtle)] h-1.5 rounded-full mt-1.5 overflow-hidden">
      <div class="bg-emerald-500 h-full rounded-full transition-all" style="width: {completedProgress}%;"></div>
    </div>
    <div class="text-[10px] text-[var(--text-muted)] mt-1 font-medium">{completedProgress}% completado</div>
  </div>

  <!-- 3. Tokens Consumidos (Visual & Calibrado) -->
  <div class="p-3 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] shadow-[var(--card-shadow)] flex flex-col justify-between">
    <div>
      <div class="flex items-center justify-between mb-0.5">
        <div class="flex items-center gap-1.5 text-[11px] font-semibold text-[var(--text-muted)]">
          <Activity size={13} class={consumedTokens > 0 ? "text-cyan-500" : "text-[var(--text-muted)]"} />
          <span>Tokens Consumidos</span>
        </div>
        <span class="text-[10px] px-1.5 py-0.2 rounded font-mono font-bold {isTokenOverBudget ? 'bg-rose-500/10 text-rose-500' : tokenConsumptionPercent > 80 ? 'bg-amber-500/10 text-amber-500' : 'bg-cyan-500/10 text-cyan-600 dark:text-cyan-400'}">
          {tokenConsumptionPercent}%
        </span>
      </div>
      <div class="flex items-baseline gap-1.5">
        <span class="text-base font-bold text-[var(--text-primary)] font-mono">{formatTokens(consumedTokens)}</span>
        <span class="text-[11px] text-[var(--text-muted)] font-mono">/ {formatTokens(estimatedTokens)} est.</span>
      </div>
    </div>
    <div class="mt-2">
      <div class="w-full bg-[var(--bg-subtle)] h-1.5 rounded-full overflow-hidden">
        <div 
          class="h-full rounded-full transition-all duration-500 {isTokenOverBudget ? 'bg-rose-500' : tokenConsumptionPercent > 80 ? 'bg-amber-500' : 'bg-gradient-to-r from-cyan-500 to-blue-500'}" 
          style="width: {Math.max(consumedTokens > 0 ? 5 : 0, tokenConsumptionPercent)}%;"
        ></div>
      </div>
      <div class="flex items-center justify-between text-[10px] text-[var(--text-muted)] mt-1 font-medium">
        <span>Restante: {formatTokens(Math.max(0, estimatedTokens - consumedTokens))}</span>
        <span class="text-[9px] text-[var(--text-muted)]">Max: {formatTokens(maxTokensBudget)}</span>
      </div>
    </div>
  </div>

  <!-- 4. Estimated & Real Cost -->
  <div class="p-3 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] shadow-[var(--card-shadow)] flex flex-col justify-between">
    <div>
      <div class="flex items-center justify-between mb-0.5">
        <div class="flex items-center gap-1.5 text-[11px] font-semibold text-[var(--text-muted)]">
          <DollarSign size={13} class="text-emerald-500" />
          <span>FinOps Cost</span>
        </div>
        <span class="text-[10px] px-1.5 py-0.2 rounded font-mono font-bold bg-emerald-500/10 text-emerald-600 dark:text-emerald-400">
          {costProgress}%
        </span>
      </div>
      <div class="flex items-baseline gap-1.5">
        <span class="text-base font-bold text-emerald-600 dark:text-emerald-400 font-mono">${consumedCostUsd.toFixed(4)}</span>
        <span class="text-[11px] text-[var(--text-muted)] font-mono">/ ${estimatedCostUsd.toFixed(2)}</span>
      </div>
    </div>
    <div class="mt-2">
      <div class="w-full bg-[var(--bg-subtle)] h-1.5 rounded-full overflow-hidden">
        <div class="bg-emerald-500 h-full rounded-full transition-all" style="width: {Math.max(consumedCostUsd > 0 ? 5 : 0, costProgress)}%;"></div>
      </div>
      <div class="text-[10px] text-[var(--text-muted)] mt-1 font-medium">
        {consumedCostUsd > 0 ? `$${(Math.max(0, estimatedCostUsd - consumedCostUsd)).toFixed(2)} restante` : 'Sin gasto acumulado'}
      </div>
    </div>
  </div>

  <!-- 5. Blockers -->
  <div class="p-3 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] shadow-[var(--card-shadow)]">
    <div class="flex items-center gap-1.5 text-[11px] font-semibold text-[var(--text-muted)] mb-0.5">
      <AlertTriangle size={13} class={blockedCount > 0 ? "text-amber-500" : "text-[var(--text-muted)]"} />
      <span>Blockers</span>
    </div>
    <div class="text-base font-bold {blockedCount > 0 ? 'text-amber-500' : 'text-[var(--text-primary)]'}">{blockedCount}</div>
    <div class="text-[10px] text-[var(--text-muted)] mt-1.5 font-medium">
      {#if blockedCount > 0}
        <span class="text-rose-500 font-bold">{blockedCount} bloqueado(s)</span>
      {:else}
        <span class="text-emerald-500 flex items-center gap-1 font-semibold"><CheckCircle2 size={10} /> 0 bloqueos activos</span>
      {/if}
    </div>
  </div>

  <!-- 6. Velocity -->
  <div class="p-3 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] shadow-[var(--card-shadow)]">
    <div class="flex items-center gap-1.5 text-[11px] font-semibold text-[var(--text-muted)] mb-0.5">
      <TrendingUp size={13} class="text-[var(--accent-cyan)]" />
      <span>Velocity Real</span>
    </div>
    <div class="text-base font-bold text-[var(--text-primary)]">{completedSp} <span class="text-xs font-normal text-[var(--text-muted)]">SP</span></div>
    <div class="text-[10px] text-[var(--text-muted)] font-medium mt-1.5">
      Meta sprint: {velocitySp} SP ({Math.round((completedSp / Math.max(1, velocitySp)) * 100)}%)
    </div>
  </div>
</div>
