use crate::HidCollection;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HidProtocol {
    Rongyuan,
    AjazzAjSeries,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RongyuanStatus {
    pub keyboard_percentage: Option<u8>,
    pub mouse_percentage: Option<u8>,
}

const RONGYUAN_RECEIVERS: &[u32] = &[
    0x0db0_197e,
    0x0db0_8e9a,
    0x145f_0376,
    0x145f_038d,
    0x14a5_c045,
    0x25aa_2008,
    0x25aa_4008,
    0x25aa_4018,
    0x3151_4011,
    0x3151_4014,
    0x3151_4017,
    0x3151_4021,
    0x3151_4027,
    0x3151_402d,
    0x3151_4038,
    0x3151_5006,
    0x3151_5007,
    0x3151_5008,
    0x3151_5020,
    0x3151_5026,
    0x3151_502b,
    0x3151_5031,
    0x3151_5037,
    0x3151_5038,
    0x3151_503d,
    0x3151_503f,
    0x3151_5040,
    0x3151_5042,
    0x3151_5045,
    0x3151_504b,
    0x3151_504e,
    0x3151_5050,
    0x3151_5052,
    0x3151_5055,
    0x3151_505a,
    0x342d_e3e0,
    0x342d_e3e1,
    0x342d_e3e2,
    0x342d_e3e6,
    0x342d_e3e7,
    0x342d_e3e8,
    0x342d_e3f5,
    0x342d_e3f6,
    0x342d_e3f7,
    0x342d_e3fb,
    0x342d_e3fc,
    0x342d_e3fd,
    0x347a_a302,
    0x347a_a305,
    0x374a_a205,
    0x374a_a217,
    0x374a_a220,
    0x374a_a223,
    0x374a_a226,
    0x374a_a229,
    0x374a_a234,
    0x374a_a237,
    0x374a_a251,
    0x374a_a263,
    0x374a_a268,
    0x374a_a311,
    0x374a_a314,
    0x374a_a319,
    0x374a_a322,
    0x374a_a329,
    0x374a_a355,
    0x379a_1804,
    0x379a_1807,
    0x38a9_0002,
    0x38ee_0000,
    0x38ee_0002,
    0x38ee_0039,
    0x391d_1a04,
    0x391d_1a08,
    0x391d_1a0e,
    0x391d_1a13,
    0x391d_1a25,
    0x391d_1a2b,
    0x391d_1a34,
    0x391d_2017,
    0x391d_2a05,
];

pub(crate) fn protocol_for(collection: &HidCollection) -> Option<HidProtocol> {
    let receiver_key = (u32::from(collection.vendor_id) << 16) | u32::from(collection.product_id);
    let is_vendor_status_collection = collection.usage_page == 0xffff
        && collection.usage == 0x0002
        && collection.feature_report_length >= 7;

    if RONGYUAN_RECEIVERS.contains(&receiver_key)
        && collection.interface_number == Some(2)
        && is_vendor_status_collection
    {
        return Some(HidProtocol::Rongyuan);
    }
    if collection.vendor_id == 0x3151
        && is_vendor_status_collection
        && collection.feature_report_length >= 65
    {
        return Some(HidProtocol::AjazzAjSeries);
    }
    None
}

pub(crate) fn parse_ajazz_report(report: &[u8]) -> Option<u8> {
    if report.len() < 4 || report[0] != 0x05 || report[1] != 0 || report[2] != 0 {
        return None;
    }
    let percentage = report[3];
    (1..=100).contains(&percentage).then_some(percentage)
}

pub(crate) fn parse_rongyuan_report(report: &[u8]) -> Option<RongyuanStatus> {
    if report.len() < 7 || report[2..=6].iter().all(|value| *value == 0) {
        return None;
    }
    let percentage =
        |value: u8, offline: u8| (offline == 0 && (1..=100).contains(&value)).then_some(value);
    Some(RongyuanStatus {
        keyboard_percentage: percentage(report[2], report[4]),
        mouse_percentage: percentage(report[3], report[5]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collection(vendor_id: u16, product_id: u16, feature_report_length: u16) -> HidCollection {
        HidCollection {
            path: String::new(),
            instance_id: None,
            vendor_id,
            product_id,
            interface_number: Some(2),
            usage_page: 0xffff,
            usage: 0x0002,
            input_report_length: 0,
            output_report_length: 0,
            feature_report_length,
        }
    }

    #[test]
    fn rongyuan_receiver_has_priority_over_generic_ajazz_family() {
        assert_eq!(
            protocol_for(&collection(0x3151, 0x402d, 65)),
            Some(HidProtocol::Rongyuan)
        );
    }

    #[test]
    fn detects_unlisted_ajazz_series_collection() {
        assert_eq!(
            protocol_for(&collection(0x3151, 0x7777, 65)),
            Some(HidProtocol::AjazzAjSeries)
        );
    }

    #[test]
    fn parses_ajazz_battery_report() {
        assert_eq!(parse_ajazz_report(&[0x05, 0x00, 0x00, 87]), Some(87));
        assert_eq!(parse_ajazz_report(&[0x05, 0x00, 0x00, 0]), None);
        assert_eq!(parse_ajazz_report(&[0x05, 0x01, 0x00, 87]), None);
        assert_eq!(parse_ajazz_report(&[0x05, 0x00, 0x00, 101]), None);
    }

    #[test]
    fn parses_rongyuan_slots_and_offline_flags() {
        let status = parse_rongyuan_report(&[0, 0, 72, 84, 1, 0, 0]).unwrap();
        assert_eq!(status.keyboard_percentage, None);
        assert_eq!(status.mouse_percentage, Some(84));
    }
}
