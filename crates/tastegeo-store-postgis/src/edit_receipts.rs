//! Operator-installed receipt table; no runtime DDL or automatic pruning.
use tastegeo_datastore_api::{EditIntent, EditReceipt, StoreError};
use tokio_postgres::Client;

/// Mutation and audit record commit together; status never claims a write.
pub(super) async fn recovery(
    client: &Client,
    command: &tastegeo_datastore_api::EditRecoveryCommand,
) -> Result<tastegeo_datastore_api::EditRecoveryState, StoreError> {
    use tastegeo_datastore_api::EditRecoveryState;
    client
        .batch_execute("SET LOCAL lock_timeout='5s'; SET LOCAL statement_timeout='10s'")
        .await
        .map_err(|_| StoreError::TransactionFailed)?;
    let row = client.query_one(if command.action == "status" {
        "SELECT generation,phase,revision FROM tastegeo_edit.recovery WHERE singleton=true"
    } else {
        "SELECT generation,phase,revision FROM tastegeo_edit.recovery WHERE singleton=true FOR UPDATE"
    }, &[]).await.map_err(|_| StoreError::TransactionFailed)?;
    let state = EditRecoveryState {
        generation: row.get(0),
        phase: row.get(1),
        revision: row.get(2),
    };
    if command.action == "status" {
        return Ok(state);
    }
    if command.revision != state.revision {
        return Err(StoreError::InvalidQuery);
    }
    if command.action == "rotate"
        && client
            .query_opt(
                "SELECT 1 FROM tastegeo_edit.recovery_events WHERE generation=$1 LIMIT 1",
                &[&command.generation],
            )
            .await
            .map_err(|_| StoreError::TransactionFailed)?
            .is_some()
    {
        return Err(StoreError::InvalidQuery);
    }
    let next = transition(&state.phase, &state.generation, command)?;
    if command.action == "verify" || command.action == "resume" {
        client
            .query(
                "SELECT key,scope,digest,result FROM tastegeo_edit.operations LIMIT 0",
                &[],
            )
            .await
            .map_err(|_| StoreError::TransactionFailed)?;
    }
    let generation = if command.action == "rotate" {
        &command.generation
    } else {
        &state.generation
    };
    let revision = command.next_revision.clone();
    client.execute("UPDATE tastegeo_edit.recovery SET generation=$1,phase=$2,revision=$3 WHERE singleton=true", &[generation,&next,&revision]).await.map_err(|_| StoreError::TransactionFailed)?;
    client.execute("INSERT INTO tastegeo_edit.recovery_events(revision,actor,action,generation,phase) VALUES($1,$2,$3,$4,$5)", &[&revision,&command.actor,&command.action,generation,&next]).await.map_err(|_| StoreError::TransactionFailed)?;
    Ok(EditRecoveryState {
        generation: generation.clone(),
        phase: next.to_owned(),
        revision,
    })
}

fn transition<'a>(
    phase: &str,
    generation: &str,
    command: &'a tastegeo_datastore_api::EditRecoveryCommand,
) -> Result<&'a str, StoreError> {
    match command.action.as_str() {
        "begin" if phase == "normal" || phase == "verified" => Ok("maintenance"),
        "rotate" if phase == "maintenance" || phase == "needs_verification" => {
            if command.generation != generation
                && command.generation.len() == 36
                && command
                    .generation
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() || b == b'-')
            {
                Ok("needs_verification")
            } else {
                Err(StoreError::InvalidQuery)
            }
        }
        "verify" if phase == "needs_verification" && generation == command.external_generation => {
            Ok("verified")
        }
        "resume" if phase == "verified" && generation == command.external_generation => {
            Ok("normal")
        }
        _ => Err(StoreError::InvalidQuery),
    }
}

pub(super) async fn lookup(client: &Client, key: &str) -> Result<Option<EditReceipt>, StoreError> {
    client
        .query_opt(
            "SELECT scope, digest, result FROM tastegeo_edit.operations WHERE key=$1",
            &[&key],
        )
        .await
        .map(|row| {
            row.map(|r| EditReceipt {
                scope: r.get(0),
                digest: r.get(1),
                result: r.get(2),
            })
        })
        .map_err(|_| StoreError::TransactionFailed)
}
pub(super) async fn claim(
    client: &Client,
    intent: &EditIntent,
) -> Result<Option<EditReceipt>, StoreError> {
    generation(client, &intent.generation).await?;
    client
        .query_one(
            "SELECT pg_advisory_xact_lock(hashtextextended('tastegeo.edit.' || $1::text, 0))",
            &[&intent.key],
        )
        .await
        .map_err(|_| StoreError::TransactionFailed)?;
    lookup(client, &intent.key).await
}
pub(super) async fn record(
    client: &Client,
    intent: &EditIntent,
    result: &str,
) -> Result<(), StoreError> {
    generation(client, &intent.generation).await?;
    if result.len() > 1_048_576 {
        return Err(StoreError::TransactionFailed);
    }
    client
        .execute(
            "INSERT INTO tastegeo_edit.operations(key,scope,digest,result) VALUES($1,$2,$3,$4)",
            &[&intent.key, &intent.scope, &intent.digest, &result],
        )
        .await
        .map(|_| ())
        .map_err(|_| StoreError::TransactionFailed)
}

/// Shared row lock fences concurrent operator generation transitions.
pub(super) async fn generation(client: &Client, expected: &str) -> Result<(), StoreError> {
    let readonly = client
        .query_one("SHOW transaction_read_only", &[])
        .await
        .map_err(|_| StoreError::TransactionFailed)?
        .get::<_, String>(0)
        == "on";
    let query = if readonly {
        "SELECT generation, phase FROM tastegeo_edit.recovery WHERE singleton=true"
    } else {
        "SELECT generation, phase FROM tastegeo_edit.recovery WHERE singleton=true FOR SHARE"
    };
    let row = client
        .query_opt(query, &[])
        .await
        .map_err(|_| StoreError::TransactionFailed)?;
    if row.is_some_and(|r| r.get::<_, String>(0) == expected && r.get::<_, String>(1) == "normal") {
        Ok(())
    } else {
        Err(StoreError::TransactionFailed)
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    #[test]
    fn requires_rotation_verification_and_external_generation() {
        let old = "11111111-1111-4111-8111-111111111111";
        let new = "22222222-2222-4222-8222-222222222222";
        let mut c = tastegeo_datastore_api::EditRecoveryCommand {
            action: "begin".into(),
            revision: String::new(),
            next_revision: String::new(),
            generation: new.into(),
            actor: "admin".into(),
            external_generation: old.into(),
        };
        assert_eq!(transition("normal", old, &c).unwrap(), "maintenance");
        c.action = "resume".into();
        assert!(transition("maintenance", old, &c).is_err());
        c.action = "verify".into();
        assert!(transition("maintenance", old, &c).is_err());
        c.action = "rotate".into();
        assert_eq!(
            transition("maintenance", old, &c).unwrap(),
            "needs_verification"
        );
        assert!(transition("normal", old, &c).is_err());
        assert!(transition("maintenance", new, &c).is_err());
        c.action = "verify".into();
        assert!(transition("needs_verification", new, &c).is_err());
        c.external_generation = new.into();
        assert_eq!(
            transition("needs_verification", new, &c).unwrap(),
            "verified"
        );
        c.action = "resume".into();
        assert_eq!(transition("verified", new, &c).unwrap(), "normal");
        c.action = "begin".into();
        assert_eq!(transition("verified", new, &c).unwrap(), "maintenance");
    }
}
