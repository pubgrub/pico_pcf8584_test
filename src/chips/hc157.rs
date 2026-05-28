#![allow(dead_code)]

use crate::{PinId, TimeNs};

// ---- 74HC157 timing (datasheet-derived) ----
pub const HC157_DATA_TO_Y_NS: TimeNs = 11;
pub const HC157_ENABLE_TO_Y_NS: TimeNs = 11;
pub const HC157_SELECT_TO_Y_NS: TimeNs = 12;

#[derive(Clone, Copy, Debug)]
pub struct Hc157 {
    pub enable_n: PinId,
    pub select: PinId,

    pub a: [PinId; 4],
    pub b: [PinId; 4],
    pub y: [PinId; 4],

    pub data_to_y_ns: TimeNs,
    pub enable_to_y_ns: TimeNs,
    pub select_to_y_ns: TimeNs,
}

impl Hc157 {
    pub const fn new(
        enable_n: PinId,
        select: PinId,
        a: [PinId; 4],
        b: [PinId; 4],
        y: [PinId; 4],
        data_to_y_ns: TimeNs,
        enable_to_y_ns: TimeNs,
        select_to_y_ns: TimeNs,
    ) -> Self {
        Self {
            enable_n,
            select,
            a,
            b,
            y,
            data_to_y_ns,
            enable_to_y_ns,
            select_to_y_ns,
        }
    }
}