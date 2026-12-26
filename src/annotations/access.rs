//! Who is acting on a document's comments, and what that lets them do.
//!
//! An operation with no actor is unrestricted: it is what every surface does
//! when reviewer identity is not switched on.

use super::Status;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Viewer,
    Commenter,
    Approver,
    Owner,
    /// A client of the agent API. It is never a reviewer.
    Agent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Actor {
    /// Shown beside the comments this actor writes.
    pub name: String,
    /// Stable across sessions, and what ownership is decided by.
    pub id: String,
    pub role: Role,
}

/// The author id of every comment the owner writes, however they arrived.
pub const OWNER_ID: &str = "owner";

impl Actor {
    pub fn can_comment(&self) -> bool {
        self.role != Role::Viewer
    }

    pub fn can_approve(&self) -> bool {
        matches!(self.role, Role::Approver | Role::Owner)
    }

    /// A comment with no author counts as the owner's.
    fn wrote(&self, author_id: Option<&str>) -> bool {
        author_id.unwrap_or(OWNER_ID) == self.id
    }

    /// Nobody rewrites someone else's words.
    pub fn can_edit(&self, author_id: Option<&str>) -> bool {
        self.can_comment() && self.wrote(author_id)
    }

    pub fn can_delete(&self, author_id: Option<&str>) -> bool {
        self.can_comment() && (self.wrote(author_id) || self.role == Role::Owner)
    }

    pub fn can_set_status(&self, author_id: Option<&str>, status: Status) -> bool {
        self.can_comment()
            && (self.wrote(author_id)
                || self.can_approve()
                || (self.role == Role::Agent && status == Status::Resolved))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(id: &str, role: Role) -> Actor {
        Actor {
            name: id.to_owned(),
            id: id.to_owned(),
            role,
        }
    }

    #[test]
    fn roles_limit_what_may_be_done_to_a_comment() {
        let theirs = Some("someone-else");
        let viewer = actor("v", Role::Viewer);
        assert!(!viewer.can_comment());
        assert!(!viewer.can_edit(Some("v")));
        assert!(!viewer.can_delete(Some("v")));

        let commenter = actor("c", Role::Commenter);
        assert!(commenter.can_edit(Some("c")) && commenter.can_delete(Some("c")));
        assert!(commenter.can_set_status(Some("c"), Status::Open));
        assert!(!commenter.can_edit(theirs) && !commenter.can_delete(theirs));
        assert!(!commenter.can_set_status(theirs, Status::Resolved));
        assert!(!commenter.can_approve());

        let approver = actor("a", Role::Approver);
        assert!(approver.can_approve() && approver.can_set_status(theirs, Status::Open));
        assert!(!approver.can_edit(theirs) && !approver.can_delete(theirs));

        let owner = actor(OWNER_ID, Role::Owner);
        assert!(owner.can_delete(theirs) && !owner.can_edit(theirs));
        assert!(owner.can_edit(None), "an unauthored comment is the owner's");
        assert!(!commenter.can_edit(None) && !commenter.can_delete(None));

        let agent = actor("agent", Role::Agent);
        assert!(agent.can_set_status(theirs, Status::Resolved));
        assert!(!agent.can_set_status(theirs, Status::Open));
        assert!(!agent.can_edit(theirs) && !agent.can_delete(theirs));
        assert!(!agent.can_approve());
    }
}
