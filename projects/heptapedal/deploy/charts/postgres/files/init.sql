-- First-init bootstrap, run once by the postgres image on an empty data dir.
-- Mirrors docker/init.sql (the docker-compose dev DB) — keep the two in sync.
CREATE EXTENSION
IF NOT EXISTS vector;
CREATE EXTENSION
IF NOT EXISTS pgcrypto;
CREATE EXTENSION
IF NOT EXISTS pg_trgm;

-- Create a new user and grant necessary permissions
CREATE USER app_user
WITH PASSWORD 'app_password';
GRANT CONNECT ON DATABASE hepta TO app_user;
GRANT USAGE, CREATE ON SCHEMA public TO app_user;
GRANT ALL ON ALL TABLES IN SCHEMA public TO app_user;
GRANT ALL ON ALL SEQUENCES IN SCHEMA public TO app_user;
ALTER DEFAULT PRIVILEGES IN SCHEMA public
GRANT ALL ON TABLES TO app_user;
ALTER DEFAULT PRIVILEGES IN SCHEMA public
GRANT ALL ON SEQUENCES TO app_user;

-- The agent authorization server (crates/agent-auth, issue #84) keeps its state
-- in a database of its own, on this same server: its own role, its own
-- database, and no grants either way. Postgres can't query across databases,
-- so app_user and agent_auth_user can't reach each other's tables. CONNECT is
-- revoked from PUBLIC so neither role can even open the other's database.
CREATE USER agent_auth_user
WITH PASSWORD 'agent_auth_password';
CREATE DATABASE agent_auth OWNER agent_auth_user;
REVOKE CONNECT ON DATABASE agent_auth FROM PUBLIC;
-- app_user's own GRANT CONNECT (above) keeps it working.
REVOKE CONNECT ON DATABASE hepta FROM PUBLIC;
