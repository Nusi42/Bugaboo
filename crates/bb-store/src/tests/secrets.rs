//! Stored secrets: encrypted at rest, bound to their name, and opened after a rotation (SEC-16).

use bb_testing::{TestResult, each_database};

use super::*;
use crate::anchor::LogSeal;
use crate::chain::Verification;
use crate::security_log::NewSecurityLogEntry;
use crate::test_support::{at, open};

fn name(text: &str) -> TechnicalName {
    TechnicalName::new(text).unwrap()
}

fn keys() -> (tempfile::TempDir, KeyRing) {
    let folder = tempfile::tempdir().unwrap();
    let ring = KeyRing::open_or_create(folder.path()).unwrap();
    (folder, ring)
}

async fn stored(database: &Database, secret: &str) -> StoredSecret {
    let mut select = Query::select();
    select
        .columns(all_columns())
        .from(Columns::Table)
        .and_where(Expr::col(Columns::Name).eq(secret));
    read_secret(&database.fetch_optional(&select).await.unwrap().unwrap()).unwrap()
}

#[tokio::test]
async fn sec_16_a_secret_comes_back_and_is_not_stored_in_the_clear() -> TestResult {
    each_database("sec_16_secret_roundtrip", async |db| {
        let database = open(db).await?;
        let (_folder, ring) = keys();
        let mail = name("mail.password");
        database
            .put_secret(&ring, &mail, b"correct horse battery staple", at(1))
            .await?;
        let value = database.get_secret(&ring, &mail).await?;
        assert_eq!(value.as_slice(), b"correct horse battery staple");

        let row = stored(&database, "mail.password").await;
        assert_eq!(row.key_id, name("k1"));
        let all = [
            &row.wrapped_key,
            &row.wrapped_nonce,
            &row.nonce,
            &row.ciphertext,
        ];
        for part in all {
            assert!(
                !part.windows(7).any(|window| window == b"correct"),
                "the value shows in the stored data"
            );
        }
        assert_eq!(row.nonce.len(), 24);

        database.put_secret(&ring, &mail, b"new", at(2)).await?;
        assert_eq!(database.get_secret(&ring, &mail).await?.as_slice(), b"new");
        assert_eq!(database.secret_names().await?, std::slice::from_ref(&mail));
        assert!(database.delete_secret(&mail).await?);
        assert!(matches!(
            database.get_secret(&ring, &mail).await,
            Err(StoreError::Secret(SecretProblem::Missing))
        ));
        Ok(())
    })
    .await
}

#[tokio::test]
async fn bad_example_changed_or_moved_data_does_not_decrypt() -> TestResult {
    each_database("sec_16_tampered_secret", async |db| {
        let database = open(db).await?;
        let (_folder, ring) = keys();
        database
            .put_secret(&ring, &name("ai.key"), b"alpha", at(1))
            .await?;
        database
            .put_secret(&ring, &name("webhook.key"), b"beta", at(1))
            .await?;
        let other = stored(&database, "webhook.key").await;

        // A flipped bit in the value.
        let mut flipped = stored(&database, "ai.key").await.ciphertext;
        flipped[0] ^= 1;
        let mut update = Query::update();
        update
            .table(Columns::Table)
            .value(Columns::Ciphertext, flipped)
            .and_where(Expr::col(Columns::Name).eq("ai.key"));
        database.execute(&update).await?;
        assert!(matches!(
            database.get_secret(&ring, &name("ai.key")).await,
            Err(StoreError::Secret(SecretProblem::Tampered))
        ));

        // The whole row of another secret copied under this name.
        let mut update = Query::update();
        update
            .table(Columns::Table)
            .value(Columns::WrappedKey, other.wrapped_key)
            .value(Columns::WrappedNonce, other.wrapped_nonce)
            .value(Columns::Nonce, other.nonce)
            .value(Columns::Ciphertext, other.ciphertext)
            .and_where(Expr::col(Columns::Name).eq("ai.key"));
        database.execute(&update).await?;
        assert!(matches!(
            database.get_secret(&ring, &name("ai.key")).await,
            Err(StoreError::Secret(SecretProblem::Tampered))
        ));

        // The key file of another installation.
        let (_other_folder, stranger) = keys();
        assert!(
            database
                .get_secret(&stranger, &name("webhook.key"))
                .await
                .is_err()
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn sec_16_rotation_wraps_every_key_again_and_drops_the_old_master_key() -> TestResult {
    each_database("sec_16_rotation", async |db| {
        let database = open(db).await?;
        let (folder, ring) = keys();
        // A copy of the key files from before the rotation, like an old backup.
        let backup = tempfile::tempdir()?;
        for file in ["master.key", "log.key"] {
            std::fs::copy(folder.path().join(file), backup.path().join(file))?;
        }
        let old_ring = KeyRing::open(backup.path(), OpenMode::ExistingOnly)?;
        for (secret, value) in [("a.one", "1"), ("b.two", "22"), ("c.three", "333")] {
            database
                .put_secret(&ring, &name(secret), value.as_bytes(), at(1))
                .await?;
        }
        let before = stored(&database, "b.two").await;

        // The security log is signed with the log key, which a rotation does not touch.
        let seal = LogSeal::new(&ring, folder.path().join("head.log"));
        for number in 0..4 {
            database
                .append_security_log(
                    &seal,
                    &NewSecurityLogEntry {
                        time: at(number),
                        person: None,
                        action: name("sign_in.ok"),
                        subject: None,
                        network: None,
                    },
                )
                .await?;
        }
        database
            .prune_in_blocks(&seal, at(100), at(100), 3, u64::MAX)
            .await?;

        assert_eq!(database.rotate_master_key(&ring, at(5)).await?, 3);
        assert_eq!(ring.ids()?, [name("k2")], "k1 is not used any more");
        assert_eq!(
            KeyRing::open(folder.path(), OpenMode::ExistingOnly)?.ids()?,
            [name("k2")],
            "the key file has only the new key"
        );
        let after = stored(&database, "b.two").await;
        assert_eq!(after.key_id, name("k2"));
        assert_ne!(after.wrapped_key, before.wrapped_key);
        assert_eq!(
            after.ciphertext, before.ciphertext,
            "the value is not touched"
        );
        for (secret, value) in [("a.one", "1"), ("b.two", "22"), ("c.three", "333")] {
            let found = database.get_secret(&ring, &name(secret)).await?;
            assert_eq!(found.as_slice(), value.as_bytes());
        }
        // The old key files no longer open the secrets.
        assert!(
            database
                .get_secret(&old_ring, &name("a.one"))
                .await
                .is_err()
        );
        // New values use the new key, and the log still verifies.
        database
            .put_secret(&ring, &name("d.four"), b"4", at(6))
            .await?;
        assert_eq!(stored(&database, "d.four").await.key_id, name("k2"));
        assert!(matches!(
            database.verify_security_log(&seal).await?,
            Verification::Valid { .. }
        ));
        Ok(())
    })
    .await
}

#[tokio::test]
async fn a_rotation_that_stops_half_way_keeps_everything_readable() -> TestResult {
    each_database("sec_16_half_rotation", async |db| {
        let database = open(db).await?;
        let (folder, ring) = keys();
        database
            .put_secret(&ring, &name("a.one"), b"1", at(1))
            .await?;
        // Step one of a rotation only: the new key is in the file, nothing re-wrapped yet.
        ring.add_key()?;
        let reopened = KeyRing::open(folder.path(), OpenMode::ExistingOnly)?;
        assert_eq!(reopened.ids()?, [name("k1"), name("k2")]);
        assert_eq!(
            database
                .get_secret(&reopened, &name("a.one"))
                .await?
                .as_slice(),
            b"1"
        );
        // The next rotation finishes the job.
        assert_eq!(database.rotate_master_key(&reopened, at(2)).await?, 1);
        assert_eq!(reopened.ids()?, [name("k3")]);
        assert_eq!(
            database
                .get_secret(&reopened, &name("a.one"))
                .await?
                .as_slice(),
            b"1"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn a_running_server_never_encrypts_with_a_key_the_command_line_retired() -> TestResult {
    each_database("sec_16_retired_key", async |db| {
        let database = open(db).await?;
        let (folder, server) = keys();
        let command_line = KeyRing::open(folder.path(), OpenMode::ExistingOnly)?;
        database
            .put_secret(&server, &name("a.one"), b"1", at(1))
            .await?;
        assert_eq!(database.rotate_master_key(&command_line, at(2)).await?, 1);
        // The server's ring has not been restarted, but it follows the key file.
        database
            .put_secret(&server, &name("b.two"), b"2", at(3))
            .await?;
        assert_eq!(stored(&database, "b.two").await.key_id, name("k2"));
        assert_eq!(
            database
                .get_secret(&server, &name("a.one"))
                .await?
                .as_slice(),
            b"1"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn bad_example_a_rotation_does_not_overwrite_a_secret_that_changed_meanwhile() -> TestResult {
    each_database("sec_16_rotation_lost_update", async |db| {
        let database = open(db).await?;
        let (_folder, ring) = keys();
        database
            .put_secret(&ring, &name("a.one"), b"old", at(1))
            .await?;
        let read_by_rotation = stored(&database, "a.one").await;
        ring.add_key()?;
        // Somebody replaces the secret after the rotation read it.
        database
            .put_secret(&ring, &name("a.one"), b"new", at(2))
            .await?;
        let newest = ring.newest()?;
        let mut transaction = database.begin().await?;
        let changed =
            rewrap_one(&mut transaction, &ring, &newest, &read_by_rotation, at(3)).await?;
        transaction.commit().await?;
        assert!(!changed, "the row was not the one that was read");
        assert_eq!(
            database.get_secret(&ring, &name("a.one")).await?.as_slice(),
            b"new"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn sec_16_missing_keys_stop_the_start_when_the_database_needs_them() -> TestResult {
    each_database("sec_16_keys_missing", async |db| {
        let database = open(db).await?;
        let folder = tempfile::tempdir()?;
        let keys_folder = folder.path().join("keys");
        // First start, empty database: the keys are made.
        let ring = database.open_keys(&keys_folder).await?;
        database
            .put_secret(&ring, &name("a.one"), b"1", at(1))
            .await?;
        // The same database, the key files gone: no new keys, a clear refusal.
        std::fs::remove_dir_all(&keys_folder)?;
        let refused = database.open_keys(&keys_folder).await;
        assert!(
            matches!(refused, Err(StoreError::KeysMissing)),
            "{refused:?}"
        );
        assert!(!keys_folder.exists(), "nothing was made");
        Ok(())
    })
    .await
}

/// A stored secret as Bugaboo 0.7.0 wrote it, before the wrapping of keys was shared with the
/// backups: the master key `k1` is 32 bytes of 7, the key of the secret 32 bytes of 9, the nonce
/// of the value 24 bytes of 1 and the nonce of the wrapping 24 bytes of 2. The bytes were made
/// once by the sealing of that version.
const WRAPPED_BY_0_7_0: &str = "d3b809f581943e8e4f3e6c8838bd1efa4fbc1203034a992cb2987665d53473da8b87f9bee9a9d0e7bc3577fcb3d007f4";
const SEALED_BY_0_7_0: &str = "c5042cd9e452674f21738b79f427c740f51c017d640ad599bd4e041d";

#[test]
fn sec_16_a_secret_stored_by_0_7_0_still_opens() -> TestResult {
    let folder = tempfile::tempdir()?;
    KeyRing::open_or_create(folder.path())?;
    std::fs::write(
        folder.path().join(crate::keys::MASTER_KEY_FILE),
        format!("k1 {}\n", "07".repeat(32)),
    )?;
    let ring = KeyRing::open(folder.path(), OpenMode::ExistingOnly)?;
    let secret = StoredSecret {
        name: name("mail.password"),
        key_id: name("k1"),
        wrapped_key: bb_core::hex::decode::<48>(WRAPPED_BY_0_7_0)
            .ok_or("not hexadecimal")?
            .to_vec(),
        wrapped_nonce: vec![2; 24],
        nonce: vec![1; 24],
        ciphertext: bb_core::hex::decode::<28>(SEALED_BY_0_7_0)
            .ok_or("not hexadecimal")?
            .to_vec(),
        updated_at: at(1),
    };
    assert_eq!(value_of(&ring, &secret)?.as_slice(), b"hunter2-mail");
    // Under another name it opens nothing: the name is part of what the wrapping authenticates.
    let moved = StoredSecret {
        name: name("ai.key"),
        ..secret
    };
    assert!(value_of(&ring, &moved).is_err());
    Ok(())
}
