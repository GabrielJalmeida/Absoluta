//! Experimental pure marker for a controlled local project and journal store.
//! Native identities are observations made by a trusted adapter, not
//! capabilities, authentication, permanent object IDs or proof of containment.

const BINDING_HEADER: &[u8] = b"ABS-FS-PROJECT-POC-1\n";
pub const PROJECT_BINDING_BYTES: usize = BINDING_HEADER.len() + 6 * 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectoryIdentity {
    device: u64,
    object: u64,
}

impl DirectoryIdentity {
    pub fn new(device: u64, object: u64) -> Option<Self> {
        (object != 0).then_some(Self { device, object })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectBinding {
    anchor: DirectoryIdentity,
    project: DirectoryIdentity,
    store: DirectoryIdentity,
}

impl ProjectBinding {
    /// The initial experimental profile uses distinct directories on one
    /// device. The host still must prove how the opened objects are related.
    pub fn new(
        anchor: DirectoryIdentity,
        project: DirectoryIdentity,
        store: DirectoryIdentity,
    ) -> Option<Self> {
        if anchor.device != project.device
            || anchor.device != store.device
            || anchor == project
            || anchor == store
            || project == store
        {
            return None;
        }
        Some(Self {
            anchor,
            project,
            store,
        })
    }

    pub fn encode(self) -> Vec<u8> {
        let mut bytes = BINDING_HEADER.to_vec();
        for identity in [self.anchor, self.project, self.store] {
            bytes.extend_from_slice(&identity.device.to_le_bytes());
            bytes.extend_from_slice(&identity.object.to_le_bytes());
        }
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != PROJECT_BINDING_BYTES {
            return None;
        }
        let rest = bytes.strip_prefix(BINDING_HEADER)?;
        let (words, remainder) = rest.as_chunks::<8>();
        if !remainder.is_empty() {
            return None;
        }
        let [a, b, c, d, e, f] = words else {
            return None;
        };
        Self::new(
            DirectoryIdentity::new(u64::from_le_bytes(*a), u64::from_le_bytes(*b))?,
            DirectoryIdentity::new(u64::from_le_bytes(*c), u64::from_le_bytes(*d))?,
            DirectoryIdentity::new(u64::from_le_bytes(*e), u64::from_le_bytes(*f))?,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn binding() -> ProjectBinding {
        ProjectBinding::new(
            DirectoryIdentity::new(7, 1).unwrap(),
            DirectoryIdentity::new(7, 2).unwrap(),
            DirectoryIdentity::new(7, 3).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn marker_round_trip_is_fixed_length_and_versioned() {
        let original = binding();
        let bytes = original.encode();
        assert_eq!(bytes.len(), PROJECT_BINDING_BYTES);
        assert_eq!(ProjectBinding::decode(&bytes), Some(original));
    }

    #[test]
    fn marker_rejects_invalid_identities_and_overlapping_objects() {
        assert!(DirectoryIdentity::new(7, 0).is_none());
        let a = DirectoryIdentity::new(7, 1).unwrap();
        let b = DirectoryIdentity::new(7, 2).unwrap();
        let c = DirectoryIdentity::new(8, 3).unwrap();
        assert!(ProjectBinding::new(a, b, c).is_none());
        assert!(ProjectBinding::new(a, a, b).is_none());
        assert!(ProjectBinding::new(a, b, a).is_none());
        assert!(ProjectBinding::new(a, b, b).is_none());
    }

    #[test]
    fn marker_rejects_truncation_trailing_bytes_and_wrong_version() {
        let bytes = binding().encode();
        for size in 0..bytes.len() {
            assert!(ProjectBinding::decode(&bytes[..size]).is_none());
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(ProjectBinding::decode(&longer).is_none());
        let mut wrong = bytes;
        wrong[0] ^= 1;
        assert!(ProjectBinding::decode(&wrong).is_none());
    }

    #[test]
    fn marker_changes_when_any_bound_object_changes() {
        let a = DirectoryIdentity::new(7, 1).unwrap();
        let b = DirectoryIdentity::new(7, 2).unwrap();
        let c = DirectoryIdentity::new(7, 3).unwrap();
        let changed = DirectoryIdentity::new(7, 4).unwrap();
        for other in [
            ProjectBinding::new(changed, b, c).unwrap(),
            ProjectBinding::new(a, changed, c).unwrap(),
            ProjectBinding::new(a, b, changed).unwrap(),
        ] {
            assert_ne!(other, binding());
            assert_ne!(other.encode(), binding().encode());
        }
    }
}
