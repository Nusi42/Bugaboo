//! The store of restricted documents on both databases (DOC-03): whether the groups of a
//! restriction are all still there, read inside the change that restricts.

use bb_app::access::PolicyStore as _;
use bb_app::documents::RestrictionStore as _;
use bb_app::ports::ChangeStore as _;
use bb_core::access::Group;
use bb_core::id::GroupId;
use bb_core::version::FIRST_VERSION;
use bb_testing::{TestResult, each_database};

use crate::auth::AuthStorage;
use crate::test_support::{event, fixture, ids};

#[tokio::test]
async fn doc_03_the_groups_of_a_restriction_are_there_only_while_none_was_deleted() -> TestResult {
    each_database("doc_03_groups_there", async |db| {
        let fixture = fixture(db).await?;
        let storage = &fixture.storage;
        let mut source = ids();
        let design = Group {
            id: GroupId::generate(&mut source)?,
            name: "Design".to_owned(),
            version: FIRST_VERSION,
        };
        let gone = GroupId::generate(&mut source)?;
        let (stored, there) = (design.clone(), design.id);
        let event = event(&mut source, 1);
        let answers = storage
            .record_change(&event, move |tx| {
                Box::pin(async move {
                    AuthStorage::insert_group(tx, &stored).await?;
                    Ok((
                        AuthStorage::groups_there(tx, vec![there]).await?,
                        AuthStorage::groups_there(tx, vec![there, gone]).await?,
                        AuthStorage::groups_there(tx, Vec::new()).await?,
                    ))
                })
            })
            .await?;
        assert_eq!(answers, (true, false, true));
        Ok(())
    })
    .await
}
