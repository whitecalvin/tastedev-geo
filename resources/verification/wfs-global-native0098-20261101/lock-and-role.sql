SET ROLE wfs_global_0098_app;
CREATE TABLE native.policy_tokens(token text PRIMARY KEY,owner text NOT NULL,duration_seconds bigint NOT NULL CHECK(duration_seconds>0),expires_at timestamptz NOT NULL);
CREATE TABLE native.policy_features(type_name text NOT NULL,feature_id text NOT NULL,token text NOT NULL REFERENCES native.policy_tokens(token) ON DELETE CASCADE,owner text NOT NULL,expires_at timestamptz NOT NULL,PRIMARY KEY(type_name,feature_id));
CREATE TABLE native.policy_mutations(type_name text NOT NULL,feature_id text NOT NULL,permit_id text NOT NULL,expires_at timestamptz NOT NULL,PRIMARY KEY(type_name,feature_id));

RESET ROLE;
CREATE INDEX policy_tokens_expires_idx ON native.policy_tokens(expires_at);
CREATE INDEX policy_features_expires_idx ON native.policy_features(expires_at);
CREATE INDEX policy_mutations_expires_idx ON native.policy_mutations(expires_at);
CREATE INDEX policy_mutations_permit_idx ON native.policy_mutations(permit_id);
ALTER SCHEMA native OWNER TO life_owner; GRANT USAGE ON SCHEMA native TO wfs_global_0098_app; GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA native TO wfs_global_0098_app;
ALTER SCHEMA reference OWNER TO life_owner; GRANT USAGE ON SCHEMA reference TO wfs_global_0098_app; GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA reference TO wfs_global_0098_app;
ALTER TABLE native.points OWNER TO life_owner; GRANT SELECT,INSERT,UPDATE,DELETE ON native.points TO wfs_global_0098_app;
ALTER TABLE reference.points OWNER TO life_owner; GRANT SELECT,INSERT,UPDATE,DELETE ON reference.points TO wfs_global_0098_app;
ALTER TABLE native.policy_tokens OWNER TO life_owner; GRANT SELECT,INSERT,UPDATE,DELETE ON native.policy_tokens TO wfs_global_0098_app;
ALTER TABLE native.policy_features OWNER TO life_owner; GRANT SELECT,INSERT,UPDATE,DELETE ON native.policy_features TO wfs_global_0098_app;
ALTER TABLE native.policy_mutations OWNER TO life_owner; GRANT SELECT,INSERT,UPDATE,DELETE ON native.policy_mutations TO wfs_global_0098_app;
GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA native,reference TO wfs_global_0098_app;
