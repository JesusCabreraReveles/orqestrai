-- Migration: 20261114000014_notifications.sql
-- Description: Sistema de Notificaciones e Inbox para el Product Owner y Agentes

CREATE TABLE IF NOT EXISTS notifications (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    recipient_id TEXT NOT NULL DEFAULT 'user-owner',
    sender_id TEXT,
    sender_name TEXT,
    notification_type TEXT NOT NULL DEFAULT 'mention', -- 'mention' | 'decision_needed' | 'sprint_completed' | 'breaker_tripped'
    title TEXT NOT NULL,
    content TEXT NOT NULL,
    link_url TEXT,
    is_read BOOLEAN NOT NULL DEFAULT 0,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_notifications_recipient ON notifications(recipient_id, is_read);
CREATE INDEX IF NOT EXISTS idx_notifications_project ON notifications(project_id);
