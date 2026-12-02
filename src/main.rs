#![no_std]
#![no_main]

use defmt::*;
use defmt_rtt as _;
use embassy_executor::Spawner;

use panic_probe as _;

use crate::boards::v2_control_board;
use crate::drivers::radio::radio::SynxRadioError;
use synx_rust::{
    reciever::{ReceiveError, ReceiverState, SynxReciever},
    synx::{SettingName, SettingString, SettingValue},
};

mod boards;
mod drivers;
pub mod utils;

const TEST_UID: u32 = 0x4788_5663;

fn stick_brightness(value: i16) -> f32 {
    let value = value.clamp(-2048, 2047);
    if value < 0 {
        1.0 - f32::from(-value) / 2048.0
    } else {
        1.0 - f32::from(value) / 2047.0
    }
}

#[cfg(test)]
mod tests {
    use super::stick_brightness;

    #[test]
    fn stick_brightness_fades_from_center_to_either_end() {
        assert_eq!(stick_brightness(0), 1.0);
        assert_eq!(stick_brightness(-2048), 0.0);
        assert_eq!(stick_brightness(2047), 0.0);
        assert!((stick_brightness(-1024) - 0.5).abs() < 0.001);
        assert!((stick_brightness(1024) - 0.5).abs() < 0.001);
    }

    #[test]
    fn stick_brightness_clamps_out_of_range_values() {
        assert_eq!(stick_brightness(i16::MIN), 0.0);
        assert_eq!(stick_brightness(i16::MAX), 0.0);
    }
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    info!("Fire Ant Control Board starting...");
    let mut board = v2_control_board::V2ControlBoard::new();

    let mut rgb = board.take_rgb();
    let radio = board.take_radio();

    rgb.blue();
    let state = ReceiverState::new(Some((TEST_UID, true))).expect("Invalid initial receiver state");
    let mut receiver = SynxReciever::from_radio(radio, state).expect("Failed to configure radio");
    receiver
        .advertise_setting(
            SettingName::make("Rx Name"),
            SettingValue::STRING(SettingString::make("Fire Ant")),
        )
        .expect("Failed to advertise receiver name");

    loop {
        match receiver.recieve().await {
            Ok(()) => {
                if receiver.time_since_last_control_value().is_some() {
                    let control = receiver.get_control_value();
                    rgb.set_rgb(
                        0.0,
                        stick_brightness(control.left_y),
                        stick_brightness(control.right_y),
                    );
                }
            }
            Err(ReceiveError::Protocol(error)) => {
                warn!("Synx error: {:?}", defmt::Debug2Format(&error))
            }
            Err(ReceiveError::Radio(SynxRadioError::InvalidRxIrq)) => {
                warn!("Rejected invalid SX1280 receive IRQ")
            }
            Err(ReceiveError::Radio(SynxRadioError::InvalidRxLength(length))) => {
                warn!("Rejected SX1280 payload length: {}", length)
            }
            Err(ReceiveError::Radio(SynxRadioError::InvalidBand(_))) => {
                core::panic!("Invalid Synx frequency band")
            }
        }
    }
}

/// Program metadata for `picotool info`
#[unsafe(link_section = ".bi_entries")]
#[used]
pub static PICOTOOL_ENTRIES: [embassy_rp::binary_info::EntryAddr; 2] = [
    embassy_rp::binary_info::rp_program_name!(c"Fire Ant Control Board"),
    embassy_rp::binary_info::rp_program_description!(c"Version 0.1.0"),
];
