// Causas de retrabajo (GET /api/retro/causes): lista fija para clasificar cada rechazo.

export interface ReworkCause {
  key: string;
  label: string;
}

let cache: ReworkCause[] | null = null;

export async function loadCauses(): Promise<ReworkCause[]> {
  if (cache) return cache;
  try {
    const res = await fetch('/api/retro/causes');
    if (res.ok) cache = await res.json();
  } catch {
    // sin conexión: el selector queda vacío y el rechazo se guarda sin clasificar
  }
  return cache ?? [];
}
