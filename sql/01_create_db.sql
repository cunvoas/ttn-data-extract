-- Exécuter en tant que superutilisateur PostgreSQL :
--   psql -U postgres -f sql/01_create_db.sql
-- Puis appliquer le schéma :
--   psql -U ttn_user -d ttn_dust_sensors -f sql/02_schema.sql

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'ttn_user') THEN
        CREATE ROLE ttn_user LOGIN PASSWORD 'change_me';
    END IF;
END
$$;

SELECT 'CREATE DATABASE ttn_dust_sensors OWNER ttn_user'
WHERE NOT EXISTS (SELECT 1 FROM pg_database WHERE datname = 'ttn_dust_sensors')\gexec
