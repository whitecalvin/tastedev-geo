ALTER SCHEMA reference OWNER TO wfs_owner; ALTER SCHEMA native OWNER TO wfs_owner;
ALTER TABLE reference.points OWNER TO wfs_owner; GRANT SELECT,INSERT,UPDATE,DELETE ON reference.points TO wfs_app;
ALTER TABLE native.points OWNER TO wfs_owner; GRANT SELECT,INSERT,UPDATE,DELETE ON native.points TO wfs_app;
ALTER TABLE native.policy_tokens OWNER TO wfs_owner; GRANT SELECT,INSERT,UPDATE,DELETE ON native.policy_tokens TO wfs_app;
ALTER TABLE native.policy_features OWNER TO wfs_owner; GRANT SELECT,INSERT,UPDATE,DELETE ON native.policy_features TO wfs_app;
ALTER TABLE native.policy_mutations OWNER TO wfs_owner; GRANT SELECT,INSERT,UPDATE,DELETE ON native.policy_mutations TO wfs_app;
GRANT USAGE ON SCHEMA reference,native TO wfs_app; GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA reference,native TO wfs_app;
