<script lang="ts">
  interface Props {
    size?: number;
    className?: string;
  }

  let { size = 36, className = '' }: Props = $props();
</script>

<div
  class="relative flex items-center justify-center flex-shrink-0 select-none {className}"
  style="width: {size}px; height: {size}px;"
>
  <img
    src="/logo-vortex.png"
    alt="OrqestrAI Logo"
    width={size}
    height={size}
    class="w-full h-full object-contain rounded-full drop-shadow-[0_2px_10px_rgba(56,189,248,0.35)] hover:scale-105 transition-transform duration-300"
  />
</div>
