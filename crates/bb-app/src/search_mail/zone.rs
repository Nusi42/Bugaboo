//! The e-mailed searches of a person after a change of their *Region* time zone (QRY-07): when
//! each next e-mail is due is worked out again in the new zone, at once. Without it a time worked
//! out in the old zone would stand until it came, and a job whose hour is no longer one of the
//! person's sends nothing, so a person who moves east would lose that day's e-mail.

use bb_core::search_mail::next_due;
use bb_core::settings::{REGION_TIME_ZONE, Scope, SettingDefinition};
use bb_core::wording::Region;

use crate::auth::{AppError, AuthStore, Ctx, internal};

impl<S: AuthStore> Ctx<'_, S> {
    /// After a change of a setting: when it is the person's own time zone, the next e-mail of each
    /// of their e-mailed searches is due at its hour in the zone that counts for them now. A job
    /// that moved one meanwhile wins: it worked it out in the zone of now too.
    pub(crate) async fn follow_the_zone(
        &self,
        scope: Scope,
        definition: &SettingDefinition,
    ) -> Result<(), AppError> {
        let Scope::Person(person) = scope else {
            return Ok(());
        };
        if definition.key() != REGION_TIME_ZONE.definition().key() {
            return Ok(());
        }
        let zone = Region::of(&self.setting_layers_of(Some(person)).await?)
            .zone()
            .clone();
        let now = self.now();
        let mails = self
            .store()
            .search_mails_of(person)
            .await
            .map_err(|error| internal::<S>(&error))?;
        for mail in mails {
            let Some(mut next) = next_due(mail.days, mail.hour, &zone, now) else {
                continue;
            };
            // A day whose e-mail went already, by the day of the new zone, gets no second one: a
            // person who moves west does not get the same day twice.
            let day = |moment: jiff::Timestamp| moment.to_zoned(zone.clone()).date();
            if mail.last_due.is_some_and(|last| day(last) == day(next)) {
                let Some(later) = next_due(mail.days, mail.hour, &zone, next) else {
                    continue;
                };
                next = later;
            }
            if next != mail.next_at {
                self.store()
                    .move_search_mail(mail.id, mail.next_at, next)
                    .await
                    .map_err(|error| internal::<S>(&error))?;
            }
        }
        Ok(())
    }
}
