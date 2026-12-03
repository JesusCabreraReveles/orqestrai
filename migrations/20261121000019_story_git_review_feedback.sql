-- Hallazgos de la revisión humana (botón "Rechazar" en Review). Se pasan al dev y a QA.
ALTER TABLE story_git ADD COLUMN review_feedback TEXT;
