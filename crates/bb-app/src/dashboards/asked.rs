//! What a ready-made box asks (UX §4.10, ADR-0050, decision 4): a project, or a project and a
//! release. The answers are written into the box's search the way a project's view writes its
//! project (`project within KEY`, [`scoped_to`]), and the release as `planned for release is
//! "NAME"`, each in place of a test of the same field at the top of the filter, so the box keeps
//! nothing beside its search.

use bb_core::ErrorCode;
use bb_core::dashboard::{BoxAsks, BoxSource, BoxSpec};
use bb_core::id::ReleaseId;
use bb_searchlang::{Expr, FieldRef, Operand, Span, Test, canonical_text, check, parse_with};

use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx};
use crate::search::{
    FieldTarget, SearchScope, Searchable, first_in_filter, readable_of, scoped_to, target_of,
};

/// The answers a person gave to what the ready-made boxes ask, as the words of the search: the
/// fields and the project's short name, and the name of the release when one was given.
pub(super) struct Answers {
    /// The fields the person may search by in the project.
    fields: Vec<Searchable>,
    /// The short name of the project.
    project: String,
    /// The name of the release, when one was given.
    release: Option<String>,
}

/// The word of the field that `target` names, for the person.
fn word_of(fields: &[Searchable], target: FieldTarget) -> Result<String, AppError> {
    fields
        .iter()
        .find(|each| each.target == target)
        .map(|each| each.field.word.clone())
        .ok_or(AppError::Refused(ErrorCode::NotFound))
}

impl Answers {
    /// Whether everything `asks` names was answered.
    fn answer(&self, asks: BoxAsks) -> bool {
        match asks {
            BoxAsks::Project => true,
            BoxAsks::Release => self.release.is_some(),
        }
    }

    /// `text` with the answers written in: the project first, then the release when it is asked.
    fn written(&self, text: &str, asks: BoxAsks) -> Result<String, AppError> {
        let readable = readable_of(&self.fields);
        let mut search =
            parse_with(text, &readable).map_err(|mistake| AppError::Mistakes(vec![mistake]))?;
        if let (BoxAsks::Release, Some(name)) = (asks, &self.release) {
            let span = Span::default();
            let word = word_of(&self.fields, FieldTarget::PlannedForRelease)?;
            let release = Expr::Field {
                field: FieldRef { word, span },
                test: Test::Is {
                    value: Operand::Text {
                        text: name.clone(),
                        span,
                    },
                    span,
                },
                span,
            };
            search = first_in_filter(search, release, |item| {
                matches!(item, Expr::Field { field, .. }
                    if target_of(&self.fields, &field.word) == Some(FieldTarget::PlannedForRelease))
            });
        }
        let word = word_of(&self.fields, FieldTarget::Project)?;
        let scoped = scoped_to(search, &self.fields, (&word, &self.project), false);
        let checked = check(scoped, &readable).map_err(AppError::Mistakes)?;
        canonical_text(checked.search())
            .ok_or_else(|| AppError::Internal("an asked box has no canonical text".into()))
    }

    /// `spec` with the answers in its search, when it asks something and everything it asks was
    /// answered; else as it is, with its stand-in.
    pub(super) fn applied(
        &self,
        spec: BoxSpec,
        asks: Option<BoxAsks>,
    ) -> Result<BoxSpec, AppError> {
        let (Some(asks), Some(BoxSource::Text(text))) = (asks, &spec.source) else {
            return Ok(spec);
        };
        if !self.answer(asks) {
            return Ok(spec);
        }
        let text = self.written(text, asks)?;
        Ok(BoxSpec {
            source: Some(BoxSource::Text(text)),
            ..spec
        })
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The answers of the person to what the boxes ask: a project they see (by ID or short name)
    /// and a release offered there (by ID). None when nothing was answered.
    ///
    /// # Errors
    /// `request.invalid` for a release without a project or an ID that is none;
    /// `resource.not-found` for a project they do not see or a release not offered there.
    pub(super) async fn answers(
        &self,
        actor: &Actor,
        (project, release): (Option<&str>, Option<&str>),
    ) -> Result<Option<Answers>, AppError> {
        let Some(address) = project else {
            return match release {
                Some(_) => Err(AppError::Refused(ErrorCode::InvalidRequest)),
                None => Ok(None),
            };
        };
        let (scope, key) = self.view_scope(Some(address)).await?;
        let (SearchScope::Within(id), Some(key)) = (scope, key) else {
            return Err(AppError::Refused(ErrorCode::NotFound));
        };
        let release = match release {
            None => None,
            Some(text) => {
                let wanted: ReleaseId = text
                    .parse()
                    .map_err(|_| AppError::Refused(ErrorCode::InvalidRequest))?;
                let shown = self.release_sight(actor).await?;
                let chain = self.chain_of(id).await?;
                let offered = self.releases_offered(&shown, &chain).await?;
                let found = offered
                    .into_iter()
                    .find(|each| each.id == wanted)
                    .ok_or(AppError::Refused(ErrorCode::NotFound))?;
                Some(found.name)
            }
        };
        let looked = self.looked_at(actor, scope, None).await?;
        Ok(Some(Answers {
            fields: looked.fields,
            project: key,
            release,
        }))
    }
}
