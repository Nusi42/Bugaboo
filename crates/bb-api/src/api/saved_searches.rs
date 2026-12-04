//! The saved-search routes (QRY-06, CFG-02, ADR-0034): `/api/v1/saved-searches` for the person's
//! own and the ones shared with them, and `/api/v1/projects/{project}/list` for the list a project
//! shows.
//!
//! A saved search is the person's own: only a session reaches it, never an access key. It is
//! private when it is made; only its maker changes, shares or deletes it. A search that is not
//! for the person is not found, as one that does not exist (ADR-0034, decision 4). The use cases
//! are in `bb-app`, behind [`AuthApi`](bb_app::auth::AuthApi).

use bb_app::access::ProjectLabel;
use bb_app::saved_searches::{
    ChangeSearch, DeleteSearch, ProjectList, ProjectListQuery, RestoreSearch, RestoredSearch,
    SaveCopy, SaveSearch, SavedSearchQuery, SavedSearchView, SearchesQuery, SetProjectList,
    ShareChoice, ShareChoicesQuery, ShareSearch, ShareView, StopSharingSearch,
};
use bb_core::id::SavedSearchId;
use bb_core::saved_search::{
    BoardOptions, CARD_LIMIT_MAX, CalendarOptions, CalendarSpan, CardLimit, Column, MapOptions,
    Presentation, SearchSet, ShareKind, ShareTarget, TimelineOptions, ViewKind, Zoom,
};
use bb_policy::{Masked, PersonRef};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;

use super::auth::AuthHandle;
use crate::errors::ApiError;
use crate::lean::FieldSpec;

mod project_list;
mod searches;

pub(crate) use searches::{scoped_list, share_choices_answer};

const SEARCHES_LIST: &str = "saved-searches";
const CHOICES_LIST: &str = "share-choices";

/// What a saved search holds, by name; the text, how it is shown and whom it is shared with only
/// when asked for.
const SEARCH_FIELDS: [FieldSpec; 9] = [
    FieldSpec::by_default("id"),
    FieldSpec::by_default("name"),
    FieldSpec::by_default("maker"),
    FieldSpec::by_default("mine"),
    FieldSpec::by_default("updated_at"),
    FieldSpec::by_default("version"),
    FieldSpec::on_request("search_text"),
    FieldSpec::on_request("presentation"),
    FieldSpec::on_request("shared_with"),
];
const CHOICE_FIELDS: [FieldSpec; 3] = [
    FieldSpec::by_default("id"),
    FieldSpec::by_default("name"),
    FieldSpec::by_default("short_name"),
];

/// One column of a list: the field by its search word, and its width if the person set one.
#[derive(Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct ColumnBody {
    /// The search word of the field (`assignedTo`).
    field: String,
    /// How wide the column is, in the units of the list; `null` for the width the list chooses.
    #[schema(required = true)]
    width: Option<u32>,
}

/// The options of a timeline view (ADR-0034; ADR-0043, decision 2). Left out, a saved search keeps
/// *Start date* and *Due date*, *Plan by effort* off and a column for each week.
#[derive(Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct TimelineOptionsBody {
    /// The date field the bars start from, by its search word; `null` for *Start date*. Set both
    /// or neither.
    #[serde(default)]
    #[schema(required = true)]
    start_field: Option<String>,
    /// The date field the bars end at, by its search word; `null` for *Due date*.
    #[serde(default)]
    #[schema(required = true)]
    end_field: Option<String>,
    /// Whether *Plan by effort* is on.
    #[serde(default)]
    plan_by_effort: bool,
    /// The zoom.
    zoom: Zoom,
    /// Whether *Deadline drivers* is on: the page then names the issues that set each end.
    #[serde(default)]
    deadline_drivers: bool,
}

impl From<&TimelineOptions> for TimelineOptionsBody {
    fn from(options: &TimelineOptions) -> Self {
        let (start_field, end_field) = options.dates.clone().unzip();
        Self {
            start_field,
            end_field,
            plan_by_effort: options.plan_by_effort,
            zoom: options.zoom,
            deadline_drivers: options.deadline_drivers,
        }
    }
}

impl TimelineOptionsBody {
    /// The date field the bars start from, when the view names one.
    pub(crate) fn start_field(&self) -> Option<&str> {
        self.start_field.as_deref()
    }

    /// The date field the bars end at, when the view names one.
    pub(crate) fn end_field(&self) -> Option<&str> {
        self.end_field.as_deref()
    }
}

impl TryFrom<TimelineOptionsBody> for TimelineOptions {
    type Error = ApiError;

    /// The options; `request.invalid` for one date field without the other.
    fn try_from(body: TimelineOptionsBody) -> Result<Self, ApiError> {
        let dates = match (body.start_field, body.end_field) {
            (Some(start), Some(end)) => Some((start, end)),
            (None, None) => None,
            _ => return Err(ApiError::new(bb_core::ErrorCode::InvalidRequest)),
        };
        Ok(Self {
            dates,
            plan_by_effort: body.plan_by_effort,
            zoom: body.zoom,
            deadline_drivers: body.deadline_drivers,
        })
    }
}

/// The soft limit of one column of a board: the column's title says "4 of 3" when more cards are in
/// it, and nothing is refused (ADR-0034, amendment of 2026-11-24).
#[derive(Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CardLimitBody {
    /// The column, by the `key` of a column of the board: the name of a status or a choice, or the
    /// word of a status group; `null` for the column of the issues without a value.
    #[serde(default)]
    #[schema(required = true)]
    column: Option<String>,
    /// The card limit of the column: above it the column's title turns orange.
    #[schema(schema_with = card_limit_schema)]
    limit: u32,
}

/// A card limit as the API description says it, from `bb_core::saved_search`.
fn card_limit_schema() -> utoipa::openapi::schema::Object {
    utoipa::openapi::schema::ObjectBuilder::new()
        .schema_type(utoipa::openapi::schema::Type::Integer)
        .minimum(Some(1))
        .maximum(Some(CARD_LIMIT_MAX))
        .description(Some(format!(
            "The card limit of the column, from 1 to {CARD_LIMIT_MAX}: above it the column's title turns orange."
        )))
        .build()
}

/// The options of a board view (ADR-0034, amendment of 2026-11-24). Left out, a saved search keeps
/// a column for each status, no rows and no card limits.
#[derive(Clone, Default, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct BoardOptionsBody {
    /// The field the columns come from, by its search word: `status group` or an own field that
    /// holds one choice; `null` for *Status*, statuses of the same name being one column.
    #[serde(default)]
    #[schema(required = true)]
    columns: Option<String>,
    /// The field the rows come from, by its search word (one the readable fields mark
    /// `timeline_group`); `null` for no rows.
    #[serde(default)]
    #[schema(required = true)]
    rows: Option<String>,
    /// *Only this project*: the board of a project leaves out its sub-projects. Left out, off.
    #[serde(default)]
    only_this_project: bool,
    /// The card limits of the columns that have one, each column once.
    #[serde(default)]
    card_limits: Vec<CardLimitBody>,
}

impl BoardOptionsBody {
    /// The field the columns come from, when the options name one.
    pub(crate) fn columns(&self) -> Option<&str> {
        self.columns.as_deref()
    }

    /// The field the rows come from, when the options name one.
    pub(crate) fn rows(&self) -> Option<&str> {
        self.rows.as_deref()
    }
}

impl From<&BoardOptions> for BoardOptionsBody {
    fn from(options: &BoardOptions) -> Self {
        Self {
            columns: options.columns.clone(),
            rows: options.rows.clone(),
            only_this_project: options.only_this_project,
            card_limits: options
                .limits
                .iter()
                .map(|each| CardLimitBody {
                    column: each.column.clone(),
                    limit: each.limit,
                })
                .collect(),
        }
    }
}

impl From<BoardOptionsBody> for BoardOptions {
    fn from(body: BoardOptionsBody) -> Self {
        Self {
            columns: body.columns,
            rows: body.rows,
            only_this_project: body.only_this_project,
            limits: body
                .card_limits
                .into_iter()
                .map(|each| CardLimit {
                    column: each.column,
                    limit: each.limit,
                })
                .collect(),
        }
    }
}

/// The options of a calendar view (ADR-0034, amendment of 2026-11-24). Left out, a saved search
/// keeps *Due date* and a month.
#[derive(Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CalendarOptionsBody {
    /// The date field the issues stand on (*Dates from*), by its search word; `null` for *Due
    /// date*.
    #[serde(default)]
    #[schema(required = true)]
    dates_field: Option<String>,
    /// What the calendar shows first.
    span: CalendarSpan,
}

impl From<&CalendarOptions> for CalendarOptionsBody {
    fn from(options: &CalendarOptions) -> Self {
        Self {
            dates_field: options.dates.clone(),
            span: options.span,
        }
    }
}

impl From<CalendarOptionsBody> for CalendarOptions {
    fn from(body: CalendarOptionsBody) -> Self {
        Self {
            dates: body.dates_field,
            span: body.span,
        }
    }
}

/// The options of a map view (*Kinds shown*, ADR-0034, amendment of 2026-11-24). Left out, a saved
/// search keeps every kind shown and *part of*.
#[derive(Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct MapOptionsBody {
    /// The IDs of the kinds of relation turned off; empty for every kind, also one made later.
    hidden_kinds: Vec<String>,
    /// Whether sub-issues and their parents are shown (*part of*).
    part_of: bool,
}

impl From<&MapOptions> for MapOptionsBody {
    fn from(options: &MapOptions) -> Self {
        Self {
            hidden_kinds: options
                .hidden_kinds
                .iter()
                .map(ToString::to_string)
                .collect(),
            part_of: options.part_of,
        }
    }
}

impl TryFrom<MapOptionsBody> for MapOptions {
    type Error = ApiError;

    fn try_from(body: MapOptionsBody) -> Result<Self, ApiError> {
        Ok(Self {
            hidden_kinds: body
                .hidden_kinds
                .iter()
                .map(|id| {
                    id.parse()
                        .map_err(|_| ApiError::new(bb_core::ErrorCode::InvalidRequest))
                })
                .collect::<Result<_, _>>()?,
            part_of: body.part_of,
        })
    }
}

/// How the results of a saved search are shown. How close together the rows are is not part of
/// it: every list follows the person's setting `appearance.spacing` (ADR-0034, amendment), and a
/// `spacing` an older client still sends is not read.
#[derive(Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct PresentationRef {
    /// The kind of view.
    view: ViewKind,
    /// The columns, in order. None at all means the columns of the project's list.
    columns: Vec<ColumnBody>,
    /// The field the rows are grouped by, by its search word.
    #[schema(required = true)]
    group_by: Option<String>,
    /// The options of the timeline, kept for every view; left out of a change, the search keeps the
    /// ones it has.
    #[serde(default)]
    timeline: Option<TimelineOptionsBody>,
    /// The options of the board, kept for every view; left out of a change, the search keeps the
    /// ones it has.
    #[serde(default)]
    board: Option<BoardOptionsBody>,
    /// The options of the calendar, kept for every view; left out of a change, the search keeps
    /// the ones it has.
    #[serde(default)]
    calendar: Option<CalendarOptionsBody>,
    /// The options of the map, kept for every view; left out of a change, the search keeps the
    /// ones it has.
    #[serde(default)]
    map: Option<MapOptionsBody>,
}

impl From<&Presentation> for PresentationRef {
    fn from(presentation: &Presentation) -> Self {
        Self {
            view: presentation.view,
            columns: presentation
                .columns
                .iter()
                .map(|column| ColumnBody {
                    field: column.field.clone(),
                    width: column.width,
                })
                .collect(),
            group_by: presentation.group_by.clone(),
            timeline: presentation
                .timeline
                .as_ref()
                .map(TimelineOptionsBody::from),
            board: presentation.board.as_ref().map(BoardOptionsBody::from),
            calendar: presentation
                .calendar
                .as_ref()
                .map(CalendarOptionsBody::from),
            map: presentation.map.as_ref().map(MapOptionsBody::from),
        }
    }
}

impl TryFrom<PresentationRef> for Presentation {
    type Error = ApiError;

    fn try_from(body: PresentationRef) -> Result<Self, ApiError> {
        Ok(Self {
            view: body.view,
            columns: body
                .columns
                .into_iter()
                .map(|column| Column {
                    field: column.field,
                    width: column.width,
                })
                .collect(),
            group_by: body.group_by,
            timeline: body.timeline.map(TimelineOptions::try_from).transpose()?,
            board: body.board.map(BoardOptions::from),
            calendar: body.calendar.map(CalendarOptions::from),
            map: body.map.map(MapOptions::try_from).transpose()?,
        })
    }
}

/// A group or a project a saved search is shared with.
#[derive(Serialize, ToSchema)]
pub(crate) struct ShareRef {
    /// A group or a project.
    kind: ShareKind,
    /// The ID of the group or the project.
    id: String,
    /// Its name; left out for a project the person may not know.
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// The short name of a project the person may know.
    #[serde(skip_serializing_if = "Option::is_none")]
    short_name: Option<String>,
}

impl From<&ShareView> for ShareRef {
    fn from(share: &ShareView) -> Self {
        match share {
            ShareView::Group { id, name } => Self {
                kind: ShareKind::Group,
                id: id.to_string(),
                name: Some(name.clone()),
                short_name: None,
            },
            ShareView::Project { id, label } => {
                let (name, short_name) = match label {
                    ProjectLabel::Visible {
                        name, short_name, ..
                    } => (Some(name.clone()), Some(short_name.clone())),
                    ProjectLabel::Hidden => (None, None),
                };
                Self {
                    kind: ShareKind::Project,
                    id: id.to_string(),
                    name,
                    short_name,
                }
            }
        }
    }
}

/// A saved search as the person sees it.
#[derive(Serialize, ToSchema)]
pub(crate) struct SavedSearchItem {
    /// The ID, in the address `/s/<id>`.
    id: String,
    /// What it is called.
    name: String,
    /// The search text, in the canonical spelling of the search language.
    search_text: String,
    /// How its results are shown.
    presentation: PresentationRef,
    /// Who made it, as the person sees people who write.
    maker: PersonRef,
    /// Whether the person made it.
    mine: bool,
    /// Whom it is shared with; only its maker is told.
    shared_with: Vec<ShareRef>,
    /// When it was last changed.
    updated_at: String,
    /// Counts up with every change. A change is made on the version that was looked at.
    version: i64,
}

impl Masked for SavedSearchItem {}

impl From<&SavedSearchView> for SavedSearchItem {
    fn from(view: &SavedSearchView) -> Self {
        Self {
            id: view.id.to_string(),
            name: view.name.clone(),
            search_text: view.text.clone(),
            presentation: PresentationRef::from(&view.presentation),
            maker: view.maker.clone(),
            mine: view.mine,
            shared_with: view.shared_with.iter().map(ShareRef::from).collect(),
            updated_at: view.updated_at.to_string(),
            version: view.version,
        }
    }
}

/// A group or a project the person may share with.
#[derive(Serialize, ToSchema)]
pub(crate) struct ShareChoiceItem {
    /// The ID of the group or the project.
    id: String,
    /// Its name.
    name: String,
    /// The short name of a project.
    #[serde(skip_serializing_if = "Option::is_none")]
    short_name: Option<String>,
}

impl Masked for ShareChoiceItem {}

impl From<&ShareChoice> for ShareChoiceItem {
    fn from(choice: &ShareChoice) -> Self {
        Self {
            id: choice.id.clone(),
            name: choice.name.clone(),
            short_name: choice.short_name.clone(),
        }
    }
}

/// A saved search that may be missing: the list a project shows (`null` for the built-in default
/// list) and what taking a search out of the trash answers (`null` for somebody who may only take
/// it out and may not open it, who is told nothing of its name or text).
#[derive(Serialize, ToSchema)]
pub(crate) struct OptionalSavedSearchBody {
    /// The saved search, when the person may open it.
    #[schema(required = true)]
    search: Option<SavedSearchItem>,
}

impl Masked for OptionalSavedSearchBody {}

impl From<&ProjectList> for OptionalSavedSearchBody {
    fn from(list: &ProjectList) -> Self {
        Self {
            search: list.search.as_ref().map(SavedSearchItem::from),
        }
    }
}

impl From<&RestoredSearch> for OptionalSavedSearchBody {
    fn from(restored: &RestoredSearch) -> Self {
        Self {
            search: restored.search.as_ref().map(SavedSearchItem::from),
        }
    }
}

/// A search to save.
#[derive(Deserialize, ToSchema)]
pub(crate) struct NewSavedSearchBody {
    /// What it is called.
    name: String,
    /// The search text.
    search_text: String,
    /// How its results are shown; a comfortable list with the columns of the project's list when
    /// left out.
    presentation: Option<PresentationRef>,
}

/// What to change in a saved search. What is left out stays as it is.
#[derive(Deserialize, ToSchema)]
pub(crate) struct ChangeSavedSearchBody {
    /// The version the person looked at; a change made meanwhile stops this one.
    version: i64,
    /// A new name.
    name: Option<String>,
    /// A new search text.
    search_text: Option<String>,
    /// A new way to show the results.
    presentation: Option<PresentationRef>,
}

/// The name of a copy.
#[derive(Deserialize, ToSchema)]
pub(crate) struct CopyBody {
    /// What the copy is called; the name of the original when left out.
    pub(crate) name: Option<String>,
}

/// The group or the project to share with.
#[derive(Deserialize, ToSchema)]
pub(crate) struct ShareBody {
    /// A group or a project.
    pub(crate) kind: ShareKind,
    /// The ID of the group or the project.
    pub(crate) id: String,
}

/// The saved search a project shows as its list.
#[derive(Deserialize, ToSchema)]
pub(crate) struct ProjectListChoiceBody {
    /// The saved search, shared with the project; `null` for the built-in default list.
    #[schema(required = true)]
    search: Option<String>,
}

/// Which saved searches to list.
#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ScopeParams {
    /// The ones the person made (`mine`, the default) or the ones shared with them (`shared`).
    pub(crate) scope: Option<SearchSet>,
}

/// Which places to list.
#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct KindParams {
    /// Groups or projects.
    pub(crate) kind: ShareKind,
}

/// The routes of saved searches and of the list of a project.
pub(crate) fn routes<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthHandle: axum::extract::FromRef<S>,
{
    OpenApiRouter::new()
        .merge(searches::routes())
        .merge(project_list::routes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perf_02_the_field_tables_name_exactly_the_fields_of_the_items() {
        let search = SavedSearchItem {
            id: String::new(),
            name: String::new(),
            search_text: String::new(),
            presentation: PresentationRef::from(&Presentation::default()),
            maker: PersonRef::Someone,
            mine: true,
            shared_with: Vec::new(),
            updated_at: String::new(),
            version: 1,
        };
        crate::lean::assert_fields_are_the_keys_of(&SEARCH_FIELDS, &search);
        let choice = ShareChoiceItem {
            id: String::new(),
            name: String::new(),
            short_name: Some(String::new()),
        };
        crate::lean::assert_fields_are_the_keys_of(&CHOICE_FIELDS, &choice);
    }
}
