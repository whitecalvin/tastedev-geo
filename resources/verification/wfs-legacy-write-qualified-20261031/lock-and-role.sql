SET ROLE wfs_app;
CREATE TABLE native.policy_tokens(token text PRIMARY KEY,owner text NOT NULL,duration_seconds bigint NOT NULL CHECK(duration_seconds>0),expires_at timestamptz NOT NULL);
CREATE TABLE native.policy_features(type_name text NOT NULL,feature_id text NOT NULL,token text NOT NULL REFERENCES native.policy_tokens(token) ON DELETE CASCADE,owner text NOT NULL,expires_at timestamptz NOT NULL,PRIMARY KEY(type_name,feature_id));
CREATE TABLE native.policy_mutations(type_name text NOT NULL,feature_id text NOT NULL,permit_id text NOT NULL,expires_at timestamptz NOT NULL,PRIMARY KEY(type_name,feature_id));

RESET ROLE;
ALTER SCHEMA reference OWNER TO wfs_owner; ALTER SCHEMA native OWNER TO wfs_owner;
ALTER TABLE reference.points OWNER TO wfs_owner; GRANT SELECT,INSERT,UPDATE,DELETE ON reference.points TO wfs_app;
ALTER TABLE native.points OWNER TO wfs_owner; GRANT SELECT,INSERT,UPDATE,DELETE ON native.points TO wfs_app;
ALTER TABLE native.policy_tokens OWNER TO wfs_owner; GRANT SELECT,INSERT,UPDATE,DELETE ON native.policy_tokens TO wfs_app;
ALTER TABLE native.policy_features OWNER TO wfs_owner; GRANT SELECT,INSERT,UPDATE,DELETE ON native.policy_features TO wfs_app;
ALTER TABLE native.policy_mutations OWNER TO wfs_owner; GRANT SELECT,INSERT,UPDATE,DELETE ON native.policy_mutations TO wfs_app;
GRANT USAGE ON SCHEMA reference,native TO wfs_app; GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA reference,native TO wfs_app;
