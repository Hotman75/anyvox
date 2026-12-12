//! VB-Cable (VB-Audio Virtual Cable): the only place that knows the cable.
//!
//! Recognised by the hardware id its driver is matched on, not by endpoint
//! names, which users can rename and which are translated.

/// Hardware id of the VB-Cable driver, seen on every endpoint of the cable.
pub(crate) const MATCHING_DEVICE_ID: &str = "VBAudioVACWDM";

/// Whether a device node's matching hardware id is VB-Cable's.
pub(crate) fn is_vb_cable(matching_id: &str) -> bool {
    matching_id.eq_ignore_ascii_case(MATCHING_DEVICE_ID)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_driver_id_only() {
        assert!(is_vb_cable("VBAudioVACWDM"));
        assert!(is_vb_cable("vbaudiovacwdm"));
        assert!(!is_vb_cable("VBAudioVACWDM2"));
        assert!(!is_vb_cable("HDAUDIO\\FUNC_01"));
    }
}
