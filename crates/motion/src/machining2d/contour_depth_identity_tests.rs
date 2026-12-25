//! #7840 pin: the kept plane readings belong to one part by its data, not by a 64-bit hash alone.
//! Provenance: synthetic box meshes; no vendor material consulted.

use super::planes::{FORCED_FINGERPRINT, FRESH_READS, Scope, Sections};
use crate::geometry::{Point3, cube};

#[test]
fn two_parts_with_one_forced_hash_never_share_planes() {
    let part = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0)).facets.to_vec();
    let other = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 12.0)).facets.to_vec();
    FORCED_FINGERPRINT.with(|c| c.set(Some(7)));
    FRESH_READS.with(|c| c.set(0));
    {
        let _scope = Scope::enter();
        Sections::new(&part, &[]).read(3.0, true).expect("reads");
        Sections::new(&part, &[]).read(3.0, true).expect("the same part still shares its plane");
        assert_eq!(FRESH_READS.with(std::cell::Cell::get), 1);
        let mut b = Sections::new(&other, &[]);
        b.read(3.0, true).expect("reads");
        assert_eq!(FRESH_READS.with(std::cell::Cell::get), 2, "the other part, same hash, reads its own plane");
        // The other part's section is its own: its top is at 12, so z = 11 cuts it but not the first part.
        assert!(b.read(11.0, true).is_ok());
    }
    FORCED_FINGERPRINT.with(|c| c.set(None));
}
