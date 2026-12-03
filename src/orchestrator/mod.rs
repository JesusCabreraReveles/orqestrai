use crate::api::events::{AppEvent, EventBroadcaster};
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tracing::{info, warn};

#[derive(Debug, Clone)]
pub struct InMemoryLease {
    pub lease_id: String,
    pub story_id: String,
    pub agent_id: String,
    pub host_id: String,
    pub generation: i64,
    pub acquired_at: Instant,
    pub last_heartbeat: Instant,
    pub ttl: Duration,
    pub is_qa_slot: bool,
    pub state: String, // "active" | "lost" | "completed" | "cancelled"
}

#[derive(Debug, Clone)]
pub struct HeartbeatAck {
    pub lease_id: String,
    pub generation: i64,
    pub remaining_seconds: u64,
    pub status: String,
}

pub struct LeaseRegistry {
    leases: Arc<RwLock<HashMap<String, InMemoryLease>>>,
    max_implementation_slots: usize,
    max_qa_slots: usize,
}

impl LeaseRegistry {
    pub fn new(max_impl: usize, max_qa: usize) -> Self {
        Self {
            leases: Arc::new(RwLock::new(HashMap::new())),
            max_implementation_slots: max_impl,
            max_qa_slots: max_qa,
        }
    }

    pub async fn acquire_lease(
        &self,
        story_id: &str,
        agent_id: &str,
        host_id: &str,
        is_qa: bool,
    ) -> Result<InMemoryLease, String> {
        let mut map = self.leases.write().await;

        // Check if there's already an active lease for this story
        let mut max_gen = 0;
        for l in map.values() {
            if l.story_id == story_id {
                if l.state == "active" {
                    return Err(format!(
                        "La historia {} ya cuenta con un lease activo ({}) en el host {}",
                        story_id, l.lease_id, l.host_id
                    ));
                }
                if l.generation > max_gen {
                    max_gen = l.generation;
                }
            }
        }

        // Check slot limits
        let active_impl_count = map.values().filter(|l| l.state == "active" && !l.is_qa_slot).count();
        let active_qa_count = map.values().filter(|l| l.state == "active" && l.is_qa_slot).count();

        if !is_qa && active_impl_count >= self.max_implementation_slots {
            return Err(format!(
                "Capacidad máxima de implementación alcanzada ({}/{} slots ocupados). Espera a que termine un agente.",
                active_impl_count, self.max_implementation_slots
            ));
        }

        if is_qa && active_qa_count >= self.max_qa_slots {
            return Err(format!(
                "Capacidad máxima de QA alcanzada ({}/{} slots ocupados).",
                active_qa_count, self.max_qa_slots
            ));
        }

        let generation = max_gen + 1;
        let lease_id = format!("lease-{}", &uuid::Uuid::new_v4().to_string()[..8]);
        let now = Instant::now();

        let ttl_secs: u64 = std::env::var("LEASE_TTL_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(45);

        let lease = InMemoryLease {
            lease_id: lease_id.clone(),
            story_id: story_id.to_string(),
            agent_id: agent_id.to_string(),
            host_id: host_id.to_string(),
            generation,
            acquired_at: now,
            last_heartbeat: now,
            ttl: Duration::from_secs(ttl_secs),
            is_qa_slot: is_qa,
            state: "active".to_string(),
        };

        map.insert(lease_id.clone(), lease.clone());
        info!(
            "⚡ Lease {} adquirido para historia {} por agente {} en host {} (Gen: {}, QA: {})",
            lease_id, story_id, agent_id, host_id, generation, is_qa
        );

        Ok(lease)
    }

    pub async fn heartbeat(&self, lease_id: &str, generation: i64) -> Result<HeartbeatAck, String> {
        let mut map = self.leases.write().await;
        let lease = map.get_mut(lease_id).ok_or_else(|| {
            format!("Lease {} no encontrado en el registro en memoria", lease_id)
        })?;

        if lease.generation != generation {
            return Err(format!(
                "FencingTokenMismatch: Generación esperada {}, pero el runner entregó {}",
                lease.generation, generation
            ));
        }

        if lease.state != "active" {
            return Err(format!("El lease {} se encuentra en estado inactivo: '{}'", lease_id, lease.state));
        }

        let elapsed = lease.last_heartbeat.elapsed();
        if elapsed > lease.ttl {
            lease.state = "lost".to_string();
            return Err(format!(
                "LeaseExpired: Han pasado {}s desde el último heartbeat (TTL: 45s)",
                elapsed.as_secs()
            ));
        }

        lease.last_heartbeat = Instant::now();
        let remaining = lease.ttl.as_secs().saturating_sub(lease.last_heartbeat.elapsed().as_secs());

        Ok(HeartbeatAck {
            lease_id: lease_id.to_string(),
            generation,
            remaining_seconds: remaining,
            status: "active".to_string(),
        })
    }

    pub async fn release_lease(&self, lease_id: &str, generation: i64, completed: bool) -> Result<(), String> {
        let mut map = self.leases.write().await;
        let lease = map.get_mut(lease_id).ok_or_else(|| {
            format!("Lease {} no encontrado para liberación", lease_id)
        })?;

        if lease.generation != generation {
            return Err(format!("FencingTokenMismatch al liberar lease"));
        }

        lease.state = if completed { "completed".to_string() } else { "cancelled".to_string() };
        info!("Lease {} liberado (Estado: {})", lease_id, lease.state);
        Ok(())
    }

    pub async fn reap_expired_leases(&self) -> Vec<InMemoryLease> {
        let mut map = self.leases.write().await;
        let mut lost = Vec::new();

        for lease in map.values_mut() {
            if lease.state == "active" && lease.last_heartbeat.elapsed() > lease.ttl {
                lease.state = "lost".to_string();
                lost.push(lease.clone());
            }
        }

        lost
    }

    pub async fn list_active(&self) -> Vec<InMemoryLease> {
        let map = self.leases.read().await;
        map.values().filter(|l| l.state == "active").cloned().collect()
    }
}

/// Tarea en segundo plano para monitorear expiración de leases en memoria
/// y sincronizar a disco en SQLite solo en la transición terminal ('lost')
pub fn start_lease_reaper_task(
    registry: Arc<LeaseRegistry>,
    pool: SqlitePool,
    broadcaster: EventBroadcaster,
) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(5));
        loop {
            interval.tick().await;
            let expired = registry.reap_expired_leases().await;
            for lost in expired {
                warn!(
                    "⚠️ DEAD-MAN WATCHDOG: Lease {} para historia {} expiró por pérdida de heartbeats",
                    lost.lease_id, lost.story_id
                );

                // Persistir estado terminal en SQLite sin saturar el WAL
                let _ = sqlx::query(
                    "UPDATE agent_leases SET state = 'lost', released_at = CURRENT_TIMESTAMP WHERE id = ?"
                )
                .bind(&lost.lease_id)
                .execute(&pool)
                .await;

                broadcaster.broadcast(AppEvent {
                    event_type: "lease_expired".to_string(),
                    payload: serde_json::json!({
                        "lease_id": lost.lease_id,
                        "story_id": lost.story_id,
                        "agent_id": lost.agent_id,
                        "generation": lost.generation,
                        "reason": "TTL_EXPIRED_NO_HEARTBEAT"
                    }),
                });
            }
        }
    });
}
