// SPDX-License-Identifier: AGPL-3.0-or-later

/// What someone may do in a library. Each includes what the ones after it may.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// People and their roles.
    Admin,
    /// The library and every ensemble.
    Library,
    /// Looks after the ensembles they lead, with their works.
    Leader,
    /// Sees their own parts.
    Member,
}

impl Role {
    pub const ALL: [Self; 4] = [Self::Admin, Self::Library, Self::Leader, Self::Member];

    /// Its identity, as in the space and in the API.
    pub fn id(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Library => "library",
            Self::Leader => "leader",
            Self::Member => "member",
        }
    }

    pub fn of_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.id() == id)
    }

    /// As people write it in a table, in English, German or Polish; nothing means member.
    pub fn read(text: &str) -> Option<Self> {
        Some(match text.trim().to_lowercase().as_str() {
            "" | "member" | "mitglied" | "członek" | "czlonek" => Self::Member,
            "leader" | "leitung" | "prowadzący" | "prowadzacy" => Self::Leader,
            "library" | "librarian" | "notenverwaltung" | "bibliotekarz" | "biblioteka" => Self::Library,
            "admin" | "administrator" => Self::Admin,
            _ => return None,
        })
    }

    /// Whether they change the library and every ensemble.
    pub fn is_staff(self) -> bool {
        matches!(self, Self::Admin | Self::Library)
    }

    /// Whether they can lead an ensemble, and see its works in full.
    pub fn can_lead(self) -> bool {
        self != Self::Member
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_in_english_and_german() {
        assert_eq!(Role::read(""), Some(Role::Member));
        assert_eq!(Role::read(" Leitung "), Some(Role::Leader));
        assert_eq!(Role::read("Notenverwaltung"), Some(Role::Library));
        assert_eq!(Role::read("Bibliotekarz"), Some(Role::Library));
        assert_eq!(Role::read("Prowadzący"), Some(Role::Leader));
        assert_eq!(Role::read("Członek"), Some(Role::Member));
        assert_eq!(Role::read("ADMIN"), Some(Role::Admin));
        assert_eq!(Role::read("Dirigent"), None);
        for role in Role::ALL {
            assert_eq!(Role::of_id(role.id()), Some(role));
            assert_eq!(Role::read(role.id()), Some(role));
        }
    }
}
