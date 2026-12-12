//! Physical device or virtual cable.

use anyvox_core::ports::devices::DeviceKind;

use crate::virtual_mic::vb_cable;

/// Enumerator of device nodes created by software rather than found on a
/// bus (PCI, USB, Bluetooth...).
const SOFTWARE_ENUMERATOR: &str = "ROOT";

/// What the device node tells about an endpoint.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct NodeTraits {
    /// Hardware id the driver was matched on.
    pub(crate) matching_id: Option<String>,
    /// Bus that enumerated the device node.
    pub(crate) enumerator: Option<String>,
}

impl NodeTraits {
    /// Whether the endpoint belongs to VB-Cable.
    pub(crate) fn is_vb_cable(&self) -> bool {
        self.matching_id
            .as_deref()
            .is_some_and(vb_cable::is_vb_cable)
    }
}

/// Classifies an endpoint. VB-Cable is always virtual; any other device
/// node created by software (root-enumerated) is assumed virtual too, which
/// remains to be checked against more virtual cables.
pub(crate) fn kind_of(traits: &NodeTraits) -> DeviceKind {
    let software = traits
        .enumerator
        .as_deref()
        .is_some_and(|name| name.eq_ignore_ascii_case(SOFTWARE_ENUMERATOR));
    if traits.is_vb_cable() || software {
        DeviceKind::Virtual
    } else {
        DeviceKind::Physical
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn traits(matching_id: Option<&str>, enumerator: Option<&str>) -> NodeTraits {
        NodeTraits {
            matching_id: matching_id.map(str::to_owned),
            enumerator: enumerator.map(str::to_owned),
        }
    }

    #[test]
    fn classifies_endpoints() {
        assert_eq!(
            kind_of(&traits(Some(vb_cable::MATCHING_DEVICE_ID), Some("ROOT"))),
            DeviceKind::Virtual
        );
        assert_eq!(
            kind_of(&traits(Some("other"), Some("root"))),
            DeviceKind::Virtual
        );
        assert_eq!(
            kind_of(&traits(Some("HDAUDIO\\FUNC_01"), Some("HDAUDIO"))),
            DeviceKind::Physical
        );
        assert_eq!(kind_of(&traits(None, None)), DeviceKind::Physical);
    }
}
