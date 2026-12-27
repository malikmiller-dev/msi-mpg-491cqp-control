//! MSI MPG 491CQP monitor definition
//!
//! This module contains the complete definition for the MSI MPG 491CQP
//! 49" ultrawide QD-OLED gaming monitor.

pub mod features;
pub mod groups;

use super::DeviceDefinition;
use crate::device::{ProductId, VendorId};
use crate::features::FeatureGroupId;

/// USB Vendor ID for MSI
const VID: u16 = 0x1462;

/// USB Product ID for MSI MPG 491CQP
const PID: u16 = 0x3FA4;

/// Create the complete definition for MSI MPG 491CQP
pub fn create_definition() -> DeviceDefinition {
    let groups = groups::create_groups()
        .into_iter()
        .filter(|g| {
            !matches!(
                g.id,
                FeatureGroupId::LogoProtection
                    | FeatureGroupId::BoundaryProtection
                    | FeatureGroupId::TaskbarProtection
            )
        })
        .map(|g| (g.id, g))
        .collect();

    DeviceDefinition::new(
        VendorId::new(VID),
        ProductId::new(PID),
        "MSI MPG 491CQP",
        features::create_features()
            .into_iter()
            .filter(|feature| !matches!(feature.code.value(), 0x960 | 0x40A | 0x8B0 | 0x8C0))
            .collect(),
        groups,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::FeatureCode;

    #[test]
    fn test_definition_basic_info() {
        let def = create_definition();
        assert_eq!(def.name, "MSI MPG 491CQP");
        assert_eq!(*def.vid, 0x1462);
        assert_eq!(*def.pid, 0x3FA4);
    }

    #[test]
    fn test_definition_features() {
        let def = create_definition();
        let features = def.features();
        assert!(!features.is_empty());
        assert!(features.len() >= 60); // We have 66+ features
    }

    #[test]
    fn test_definition_feature_lookup() {
        let def = create_definition();

        // By name
        let brightness = def.get_feature_by_name("brightness");
        assert!(brightness.is_some());
        assert_eq!(brightness.unwrap().display_name, "Brightness");

        // By code
        let code = brightness.unwrap().code;
        let brightness2 = def.get_feature(&code);
        assert!(brightness2.is_some());
        assert_eq!(brightness2.unwrap().name, "brightness");
    }

    #[test]
    fn dangerous_codes_are_not_in_normal_catalog() {
        let def = create_definition();
        for code in [0x960, 0x40A, 0x8B0, 0x8C0] {
            assert!(def.get_feature(&FeatureCode::new(code)).is_none());
        }
    }

    #[test]
    fn ambiguous_oled_settings_are_read_only() {
        let def = create_definition();
        for name in [
            "protect_notice",
            "static_screen_detection_raw",
            "taskbar_detection_raw",
            "boundary_detection_raw",
        ] {
            assert!(def.get_feature_by_name(name).unwrap().validate(1).is_err());
        }
        assert!(def.get_feature_by_name("taskbar_detection").is_none());
        assert!(def.get_group(FeatureGroupId::TaskbarProtection).is_none());
        assert!(def.get_group(FeatureGroupId::LogoProtection).is_none());
        assert!(def.get_group(FeatureGroupId::BoundaryProtection).is_none());
    }

    #[test]
    fn test_definition_groups() {
        let def = create_definition();
        let groups = def.groups();
        assert!(!groups.is_empty());

        // Check specific group exists
        let color_cal = def.get_group(FeatureGroupId::ColorCalibration);
        assert!(color_cal.is_some());
        assert_eq!(color_cal.unwrap().display_name, "Color Calibration");
    }
}
