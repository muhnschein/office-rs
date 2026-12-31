// SPDX-License-Identifier: LGPL-2.1-or-later
use netvfs_bridge_proto::{BridgeError, ErrorName};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    NoNetvfs,
    SignIn,
    Identity,
    Unreachable,
    Busy,
    NotAllowed,
    Missing,
    NameTaken,
    BadName,
    Full,
    TooLarge,
    KeepsChanging,
    PhoneDisk,
    Unsupported,
    Stopped,
    Failed,
}

impl Trouble {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::NoNetvfs => "no-netvfs",
            Self::SignIn => "sign-in",
            Self::Identity => "identity",
            Self::Unreachable => "unreachable",
            Self::Busy => "busy",
            Self::NotAllowed => "not-allowed",
            Self::Missing => "missing",
            Self::NameTaken => "name-taken",
            Self::BadName => "bad-name",
            Self::Full => "full",
            Self::TooLarge => "too-large",
            Self::KeepsChanging => "keeps-changing",
            Self::PhoneDisk => "phone-disk",
            Self::Unsupported => "unsupported",
            Self::Stopped => "stopped",
            Self::Failed => "failed",
        }
    }
}

impl From<ErrorName> for Trouble {
    fn from(name: ErrorName) -> Self {
        match name {
            ErrorName::AuthFailed => Self::SignIn,
            ErrorName::ServerIdentityUnknown
            | ErrorName::ServerIdentityChanged
            | ErrorName::SecurityPolicy => Self::Identity,
            ErrorName::NetworkUnreachable | ErrorName::Timeout | ErrorName::ConnectionLost => {
                Self::Unreachable
            }
            ErrorName::Locked | ErrorName::TooManyConnections | ErrorName::RateLimited => Self::Busy,
            ErrorName::PermissionDenied | ErrorName::ReadOnlyFilesystem => Self::NotAllowed,
            ErrorName::NotFound | ErrorName::NotADirectory => Self::Missing,
            ErrorName::AlreadyExists => Self::NameTaken,
            ErrorName::InvalidName => Self::BadName,
            ErrorName::NoSpace => Self::Full,
            ErrorName::Unsupported | ErrorName::IsADirectory => Self::Unsupported,
            ErrorName::Canceled => Self::Stopped,
            ErrorName::ProtocolError
            | ErrorName::Internal
            | ErrorName::DirectoryNotEmpty
            | ErrorName::TargetChanged => Self::Failed,
        }
    }
}

impl From<BridgeError> for Trouble {
    fn from(error: BridgeError) -> Self {
        match error {
            BridgeError::Disconnected(_) => Self::Unreachable,
            other => other.error_name().map_or(Self::Failed, Self::from),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn what_the_user_can_do_something_about_is_told_apart() {
        for (name, trouble) in [
            (ErrorName::AuthFailed, "sign-in"),
            (ErrorName::ServerIdentityChanged, "identity"),
            (ErrorName::Timeout, "unreachable"),
            (ErrorName::Locked, "busy"),
            (ErrorName::PermissionDenied, "not-allowed"),
            (ErrorName::NotFound, "missing"),
            (ErrorName::AlreadyExists, "name-taken"),
            (ErrorName::InvalidName, "bad-name"),
            (ErrorName::NoSpace, "full"),
            (ErrorName::Unsupported, "unsupported"),
            (ErrorName::Canceled, "stopped"),
            (ErrorName::Internal, "failed"),
        ] {
            let error = BridgeError::remote(name, "why");
            assert_eq!(Trouble::from(error).name(), trouble, "{name}");
        }
    }

    #[test]
    fn a_bridge_that_is_gone_is_out_of_reach_and_a_name_from_the_future_a_failure() {
        assert_eq!(
            Trouble::from(BridgeError::Disconnected(String::new())),
            Trouble::Unreachable
        );
        assert_eq!(
            Trouble::from(BridgeError::InvalidArgs(String::new())),
            Trouble::Failed
        );
        let mut newer = BridgeError::remote(ErrorName::Internal, "");
        if let BridgeError::Remote { name, .. } = &mut newer {
            name.push_str("Affairs");
        }
        assert_eq!(Trouble::from(newer), Trouble::Failed);
    }

    #[test]
    fn every_trouble_has_a_name_of_its_own() {
        let all = [
            Trouble::NoNetvfs,
            Trouble::SignIn,
            Trouble::Identity,
            Trouble::Unreachable,
            Trouble::Busy,
            Trouble::NotAllowed,
            Trouble::Missing,
            Trouble::NameTaken,
            Trouble::BadName,
            Trouble::Full,
            Trouble::TooLarge,
            Trouble::KeepsChanging,
            Trouble::PhoneDisk,
            Trouble::Unsupported,
            Trouble::Stopped,
            Trouble::Failed,
        ];
        let names: BTreeSet<_> = all.into_iter().map(Trouble::name).collect();
        assert_eq!(names.len(), all.len());
    }
}
