// Dueño humano (Product Owner) de esta instalación. Se carga una vez desde /api/me
// (configurable en el backend con ORQESTRAI_OWNER_ID / ORQESTRAI_OWNER_NAME).

export interface Owner {
  id: string;
  name: string;
  role: string;
  provider: string;
  model_name: string;
  status: string;
}

export const owner = $state<Owner>({
  id: 'user-owner',
  name: 'Owner',
  role: 'product_owner',
  provider: 'human',
  model_name: 'human',
  status: 'active',
});

let loading: Promise<void> | null = null;

export function loadOwner(): Promise<void> {
  if (!loading) {
    loading = fetch('/api/me')
      .then(res => (res.ok ? res.json() : null))
      .then((data: Partial<Owner> | null) => {
        if (data?.id) Object.assign(owner, data);
      })
      .catch(() => {});
  }
  return loading;
}

/** Variantes con las que un agente puede mencionar al dueño (sin '@', en minúsculas). */
export function ownerMentionKeys(): string[] {
  const keys = new Set<string>([owner.id.toLowerCase()]);
  const short = owner.id.replace(/^user-/, '').toLowerCase();
  if (short) keys.add(short);
  const first = owner.name.trim().split(/\s+/)[0]?.toLowerCase();
  if (first && first !== 'owner') keys.add(first);
  return [...keys];
}
