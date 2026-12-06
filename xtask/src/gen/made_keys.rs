//! The messages that the words of the enums make (`derived_key!` in `bb-core`): no code writes
//! these keys as a string. TXT-CATALOG counts them as used, and the generator of the message
//! parts puts them on the first page, because the server sends them by key and any page may show
//! them.

use bb_core::ErrorCode;
use bb_core::access::{FieldLevel, PeopleLevel};
use bb_core::agent_work::{AgentWorkState, BriefPart};
use bb_core::ai::{AuthorKind, Tool};
use bb_core::fields::Field;
use bb_core::holidays::{Holiday, Region as HolidayRegion};
use bb_core::issue::{IssueIcon, Priority, StatusGroup};
use bb_core::keeping::{KeepGroup, KeepKind, LengthUnit};
use bb_core::many_changes::{ManyChangeStatus, SkipReason};
use bb_core::message::MessageKey;
use bb_core::notification::NotificationKind;
use bb_core::own_fields::{ChoiceColor, FieldFor, FieldType, Look};
use bb_core::people_kinds::PeopleKind;
use bb_core::personal::{Basis, Category, Link};
use bb_core::plan::warning::{
    CANNOT_FIT_ON_THE_DUE_DAY, DELAY_OF_GOAL, DELAY_OF_GOAL_AWAY, DELAY_OF_GOAL_AWAY_WEEKS,
    WarningKind, WayOut,
};
use bb_core::readable_id::IdMode;
use bb_core::time::entry::StarterField;
use bb_core::working_time::Preset;
use bb_policy::{Permission, StartingRole, Topic};

/// The messages of the words of agent work: where the work is, and what a brief lacks.
fn agent_work_keys() -> Vec<Made> {
    let states = AgentWorkState::ALL.iter().map(|state| Made {
        key: state.name(),
        word: format!("the state of agent work `{}`", state.code()),
    });
    let lacks = BriefPart::ALL.iter().map(|lack| Made {
        key: lack.name(),
        word: format!("the part of a brief `{}`", lack.code()),
    });
    states.chain(lacks).collect()
}

/// The messages of the words of public holidays: the regions that can be chosen and the days.
fn holiday_keys() -> Vec<Made> {
    let regions = HolidayRegion::ALL.iter().map(|region| Made {
        key: region.name(),
        word: format!("the region of public holidays `{}`", region.code()),
    });
    let days = Holiday::ALL.iter().map(|holiday| Made {
        key: holiday.name(),
        word: format!("the public holiday `{}`", holiday.code()),
    });
    regions.chain(days).collect()
}

/// The messages of the personal-data marks and links that *Download my data* writes: the purpose
/// of each category, the name of each legal basis, what the person is to a row and the plain name
/// of each kind of record that names a person and the title of each of its columns.
fn privacy_keys() -> Vec<Made> {
    let purposes = Category::ALL.iter().map(|category| Made {
        key: category.purpose(),
        word: format!("the category of personal data `{}`", category.code()),
    });
    let bases = Basis::ALL.iter().map(|basis| Made {
        key: basis.name(),
        word: format!("the legal basis `{}`", basis.code()),
    });
    let links = Link::ALL.iter().map(|link| Made {
        key: link.name(),
        word: format!("the link of a person `{}`", link.code()),
    });
    let kinds = bb_core::entities::ALL.iter().filter_map(|marks| {
        marks.title().map(|key| Made {
            key,
            word: format!("the kind of record `{}`", marks.name()),
        })
    });
    let columns = bb_core::entities::ALL.iter().flat_map(|marks| {
        marks.fields().iter().filter_map(|field| {
            field.title().map(|key| Made {
                key,
                word: format!(
                    "the column `{}` of the kind of record `{}`",
                    field.name(),
                    marks.name()
                ),
            })
        })
    });
    purposes
        .chain(bases)
        .chain(links)
        .chain(kinds)
        .chain(columns)
        .collect()
}

/// The messages of the plan of the timeline: the sentence of each kind of warning, the three sentences
/// of a late goal, and the ways out.
fn plan_keys() -> Vec<Made> {
    let kinds = WarningKind::ALL.iter().map(|kind| Made {
        key: kind.sentence(),
        word: format!("the plan warning `{}`", kind.code()),
    });
    let others = [
        DELAY_OF_GOAL,
        DELAY_OF_GOAL_AWAY,
        DELAY_OF_GOAL_AWAY_WEEKS,
        CANNOT_FIT_ON_THE_DUE_DAY,
    ]
    .into_iter()
    .map(|key| Made {
        key,
        word: format!("the sentence of a plan warning `{key}`"),
    });
    let ways = WayOut::ALL.iter().map(|way| Made {
        key: way.label(),
        word: format!("the way out of a plan warning `{}`", way.code()),
    });
    kinds.chain(others).chain(ways).collect()
}

/// The messages of *Keep and delete rules*: the name, the reason and the count of each kind of
/// data, the two groups with what happens in each, and the units of a keep period.
fn keep_keys() -> Vec<Made> {
    let kinds = KeepKind::ALL.iter().flat_map(|kind| {
        [kind.name(), kind.why(), kind.count()].map(|key| Made {
            key,
            word: format!("the kind of kept data `{}`", kind.code()),
        })
    });
    let groups = KeepGroup::ALL.iter().flat_map(|group| {
        [group.name(), group.then()].map(|key| Made {
            key,
            word: format!("the group of keep rules `{}`", group.code()),
        })
    });
    let units = LengthUnit::ALL.iter().map(|unit| Made {
        key: unit.name(),
        word: format!("the unit of a keep period `{}`", unit.code()),
    });
    kinds.chain(groups).chain(units).collect()
}

/// A message that the word of an enum makes, and the word.
pub(crate) struct Made {
    pub(crate) key: MessageKey,
    pub(crate) word: String,
}

/// The messages of the words that have a list of their own above.
/// The names of the states of a release (ADR-0049).
fn release_keys() -> Vec<Made> {
    bb_core::project_release::ReleaseState::ALL
        .iter()
        .map(|state| Made {
            key: state.name(),
            word: format!("the state of a release `{}`", state.code()),
        })
        .collect()
}

/// The titles of the ready-made boxes of a dashboard (ADR-0050, decision 4).
fn ready_made_keys() -> Vec<Made> {
    bb_core::dashboard::ReadyMade::ALL
        .iter()
        .map(|which| Made {
            key: which.title(),
            word: format!("the ready-made box `{}`", which.code()),
        })
        .collect()
}

/// The names of the ready-made pages an organization starts with (ADR-0051, decision 9).
fn starting_page_keys() -> Vec<Made> {
    bb_core::document::ready_made::StartingPage::ALL
        .iter()
        .map(|page| Made {
            key: page.name(),
            word: format!("the ready-made page `{}`", page.code()),
        })
        .collect()
}

fn listed_keys() -> Vec<Made> {
    [
        agent_work_keys(),
        release_keys(),
        ready_made_keys(),
        starting_page_keys(),
        privacy_keys(),
        holiday_keys(),
        plan_keys(),
        keep_keys(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Every message that the words of the enums make (`derived_key!` in `bb-core`): the code
/// does not write these keys, so the check finds them here.
pub(crate) fn made_keys() -> Vec<Made> {
    fn made(kind: &str, word: &str, key: MessageKey) -> Made {
        Made {
            key,
            word: format!("{kind} `{word}`"),
        }
    }
    let mut keys = Vec::new();
    for code in ErrorCode::ALL {
        keys.push(made("the error code", code.code(), code.message()));
    }
    for permission in Permission::ALL {
        keys.push(made(
            "the permission",
            permission.code(),
            permission.sentence(),
        ));
    }
    for topic in Topic::ALL {
        keys.push(made("the topic", topic.code(), topic.name()));
    }
    for role in StartingRole::ALL {
        keys.push(made("the starting role", role.code(), role.name()));
    }
    for kind in PeopleKind::ALL {
        keys.push(made(
            "the kind of people information",
            kind.code(),
            kind.name(),
        ));
    }
    for tool in Tool::ALL {
        keys.push(made("the AI tool", tool.code(), tool.description()));
    }
    for author in AuthorKind::ALL {
        keys.push(made("the kind of author", author.code(), author.label()));
    }
    for field in Field::ALL {
        keys.push(made("the field", field.code(), field.name()));
    }
    keys.extend(listed_keys());
    for group in StatusGroup::ALL {
        keys.push(made("the status group", group.code(), group.name()));
    }
    for priority in Priority::ALL {
        keys.push(made("the priority", priority.code(), priority.name()));
    }
    for icon in IssueIcon::ALL {
        keys.push(made("the icon of an issue type", icon.code(), icon.name()));
    }
    for mode in IdMode::ALL {
        keys.push(made("the mode of issue IDs", mode.code(), mode.name()));
    }
    for preset in Preset::ALL {
        keys.push(made(
            "the preset of the working-time rules",
            preset.code(),
            preset.name(),
        ));
    }
    for level in FieldLevel::ALL {
        keys.push(made("the field level", level.code(), level.name()));
    }
    for kind in FieldType::ALL {
        keys.push(made("the example of the kind", kind.code(), kind.example()));
        keys.push(made("the kind of an own field", kind.code(), kind.name()));
    }
    for what in FieldFor::ALL {
        keys.push(made("what an own field is for", what.code(), what.name()));
    }
    for starter in StarterField::ALL {
        keys.push(made("the starter field", starter.code(), starter.name()));
    }
    for color in ChoiceColor::ALL {
        keys.push(made("the color of a choice", color.code(), color.name()));
    }
    for look in Look::ALL {
        keys.push(made("the look of an own field", look.code(), look.name()));
    }
    for level in PeopleLevel::ALL {
        keys.push(made("the people level", level.code(), level.name()));
    }
    for reason in SkipReason::ALL {
        keys.push(made(
            "why an issue is left alone",
            reason.code(),
            reason.name(),
        ));
    }
    for status in ManyChangeStatus::ALL {
        keys.push(made(
            "the status of a run of many changes",
            status.code(),
            status.name(),
        ));
    }
    for kind in NotificationKind::ALL {
        keys.push(made("the kind of notification", kind.code(), kind.label()));
    }
    keys
}
