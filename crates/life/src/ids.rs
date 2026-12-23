//! Strongly typed identifiers for the personal-life domain modules.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! define_id {
    ($name:ident) => {
        #[doc = concat!("Stable UUID identifier for ", stringify!($name), ".")]
        #[derive(
            Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(Uuid);

        impl $name {
            /// Create a fresh random identifier.
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }

            /// Wrap an existing UUID.
            pub fn from_uuid(value: Uuid) -> Self {
                Self(value)
            }

            /// Return the underlying UUID.
            pub fn as_uuid(self) -> Uuid {
                self.0
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(formatter)
            }
        }

        impl FromStr for $name {
            type Err = uuid::Error;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Ok(Self(Uuid::parse_str(value)?))
            }
        }

        impl From<Uuid> for $name {
            fn from(value: Uuid) -> Self {
                Self(value)
            }
        }
    };
}

define_id!(GoalId);
define_id!(MilestoneId);
define_id!(CalendarEventId);
define_id!(JournalEntryId);
define_id!(ProjectId);
define_id!(ProjectMilestoneId);
define_id!(ProjectSessionId);
define_id!(RoutineId);
define_id!(WellnessLogId);
define_id!(IngredientId);
define_id!(RecipeId);
define_id!(MealPlanEntryId);
define_id!(MealSlotId);
define_id!(RecipeIngredientId);
define_id!(SupplementId);
define_id!(SupplementIntakeId);
define_id!(InventoryItemId);
define_id!(MaintenanceRecordId);
define_id!(ReminderId);
define_id!(ReminderLogId);
define_id!(StockMovementId);
define_id!(ShoppingItemId);
define_id!(LabelId);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_through_display_and_parse() {
        let id = GoalId::new();
        let parsed: GoalId = id.to_string().parse().expect("parse id");
        assert_eq!(id, parsed);
    }
}
