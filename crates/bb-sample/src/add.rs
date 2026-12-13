//! Adding to a sample that exists (`bb-sample --large --add-documents`): a large dataset made
//! before the documents were part of it gets them without being made again, which takes an hour.
//!
//! The data folder is opened as a server opens it, and its database is migrated to the newest
//! schema. The people are the fifty of the seed in the output's `sample.json`, as at the first run;
//! their IDs are read from the database and their passwords from `sign-in.txt`, which stays as it
//! is. The clock stands [`ADDED_BEFORE_START`] before the end of the dataset, after everything it
//! holds, and draws its IDs from a stream of its own that depends on how many events the dataset
//! holds, so no ID of the first run or of an earlier addition comes again.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use bb_app::auth::{AccountStore as _, AuthApi, SignIn, sign_in};
use bb_core::time::SECONDS_PER_DAY;

use crate::clock::SampleClock;
use crate::error::{SampleError, Step};
use crate::generate::{
    Later, MadePerson, Options, Sample, Target, World, moment, request, sign_out,
};
use crate::names::NameList;
use crate::open::{Opened, open, services_on};
use crate::people_plan::sample_people;

/// How long before the end of the dataset the addition is dated.
pub const ADDED_BEFORE_START: i64 = SECONDS_PER_DAY / 12;

/// Mixed into the seed of the clock's IDs, so they are not those of the first run.
const ADDED_STREAM: u64 = 0xADD0_D0C5;

/// The ways to sign in of one line of `sign-in.txt`: the password, the secret of the code app and
/// the access key.
type Ways = (String, Option<String>, Option<String>);

/// The ways to sign in of `sign-in.txt` by e-mail address; comment lines and the lines of the
/// agents' keys are left out.
fn ways_by_email(text: &str) -> BTreeMap<String, Ways> {
    let some = |field: Option<&str>| field.filter(|value| !value.is_empty()).map(str::to_owned);
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let email = fields.next()?;
            let password = fields.next()?;
            let _role = fields.next()?;
            let _name = fields.next()?;
            Some((
                email.to_owned(),
                (
                    password.to_owned(),
                    some(fields.next()),
                    some(fields.next()),
                ),
            ))
        })
        .collect()
}

/// Opens the sample of `options` in `data_folder` on `target`, whose ways to sign in are
/// `sign_in_text`, and runs `later` on it (see the module); then what a server reads from the
/// events.
///
/// # Errors
/// [`SampleError::PersonMissing`] when a person of the seed is not in the database or in
/// `sign-in.txt`; [`SampleError`] for a folder or database that fails and for a use case that
/// refuses a step.
pub async fn add_to<L: Later>(
    options: &Options,
    data_folder: &Path,
    target: &Target,
    sign_in_text: &str,
    later: &mut L,
) -> Result<Sample, SampleError> {
    let plan = sample_people(options.seed, &NameList::bundled()?)?;
    let at = moment(options.start, -ADDED_BEFORE_START)?;
    let opened = open(data_folder, target, at).await?;
    // The stream of IDs depends on how many events the dataset holds: an addition never draws the
    // IDs of the first run or of an addition before it at the same moment.
    let events = opened.database.last_event_place().await?;
    let clock = Arc::new(SampleClock::at(
        at,
        options.seed ^ ADDED_STREAM ^ events.unsigned_abs(),
    ));
    let services = services_on(&opened, clock.clone(), data_folder)?;
    let Opened {
        database,
        storage,
        seal,
        ..
    } = opened;
    let ways = ways_by_email(sign_in_text);
    let mut people = Vec::with_capacity(plan.len());
    for person in plan {
        let (password, code_app_secret, access_key) = ways
            .get(&person.email)
            .cloned()
            .ok_or(SampleError::PersonMissing)?;
        let id = storage
            .account_by_email(&person.email)
            .await?
            .ok_or(SampleError::PersonMissing)?
            .person
            .id;
        people.push(MadePerson {
            person,
            id,
            password,
            code_app_secret,
            access_key,
        });
    }
    let administrator = people.first().ok_or(SampleError::PersonMissing)?;
    let started = sign_in(
        &services.ctx(request()),
        SignIn {
            email: administrator.person.email.clone(),
            password: administrator.password.clone(),
            previous_session: None,
        },
    )
    .await
    .map_err(|error| SampleError::step(Step::SigningIn, &error))?;
    let world = World {
        services: &services,
        storage: &storage,
        administrator_session: &started.session_token,
        people: &people,
        clock: &clock,
        start: options.start,
        seed: options.seed,
    };
    later.after_people(&world).await?;
    world.catch_up().await?;
    let api: &dyn AuthApi = &services;
    sign_out(api, started.session_token.clone()).await?;
    Ok(Sample {
        data_folder: data_folder.to_path_buf(),
        left_behind: later.left_behind(),
        options: *options,
        people,
        database,
        storage,
        seal,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ways_to_sign_in_are_read_by_address_and_comments_are_left_out() {
        let text = "# how to sign in\n\
            ada@bugaboo.example\tPW-1\tadministrator\tAda\n\
            wei@bugaboo.example\tPW-2\tcontributor\tWei\tSECRET\n\
            ida@bugaboo.example\tPW-3\tviewer\tIda\t\tbb_key\n\
            # agent\tHelper\tada@bugaboo.example\tbb_agent\n";
        let ways = ways_by_email(text);
        assert_eq!(ways.len(), 3);
        assert_eq!(ways["ada@bugaboo.example"], ("PW-1".to_owned(), None, None));
        assert_eq!(
            ways["wei@bugaboo.example"],
            ("PW-2".to_owned(), Some("SECRET".to_owned()), None)
        );
        assert_eq!(
            ways["ida@bugaboo.example"],
            ("PW-3".to_owned(), None, Some("bb_key".to_owned()))
        );
    }
}
