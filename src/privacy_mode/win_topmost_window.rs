// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

use super::{
    privacy_screen_config,
    win_curtain_window::CurtainController,
    PrivacyMode, PrivacyModeState, INVALID_PRIVACY_MODE_CONN_ID,
    PRIVACY_MODE_IMPL_WIN_EXCLUDE_FROM_CAPTURE,
};
use hbb_common::{allow_err, log, ResultType};

pub(super) const PRIVACY_MODE_IMPL: &str = "privacy_mode_impl_mag";

// Kept for backwards compatibility with platform/windows.rs and win_mag.rs
pub const ORIGIN_PROCESS_EXE: &'static str = "C:\\Windows\\System32\\RuntimeBroker.exe";
pub const WIN_TOPMOST_INJECTED_PROCESS_EXE: &'static str = "RuntimeBroker_rustdesk.exe";
pub const INJECTED_PROCESS_EXE: &'static str = WIN_TOPMOST_INJECTED_PROCESS_EXE;
pub(super) const PRIVACY_WINDOW_CLASS: &'static str = "RustDeskPrivacyWindowClass";
pub(super) const PRIVACY_WINDOW_NAME: &'static str = "RustDeskPrivacyWindow";

pub struct PrivacyModeImpl {
    impl_key: String,
    conn_id: i32,
    curtain: Option<CurtainController>,
}

impl PrivacyMode for PrivacyModeImpl {
    fn is_async_privacy_mode(&self) -> bool {
        false
    }

    fn init(&self) -> ResultType<()> {
        Ok(())
    }

    fn clear(&mut self) {
        allow_err!(self.turn_off_privacy(self.conn_id, None));
    }

    fn turn_on_privacy(&mut self, conn_id: i32) -> ResultType<bool> {
        if self.check_on_conn_id(conn_id)? {
            log::debug!("Privacy mode of conn {} is already on", conn_id);
            return Ok(true);
        }

        let (actor_name, actor_id) = super::get_privacy_actor();
        let render_data = privacy_screen_config::resolve_for_session(&actor_name, &actor_id);
        let exclude_from_capture = self.impl_key == PRIVACY_MODE_IMPL_WIN_EXCLUDE_FROM_CAPTURE;

        super::win_input::hook()?;
        match CurtainController::show(render_data, exclude_from_capture) {
            Ok(curtain) => {
                self.curtain = Some(curtain);
                self.conn_id = conn_id;
                Ok(true)
            }
            Err(e) => {
                allow_err!(super::win_input::unhook());
                Err(e)
            }
        }
    }

    fn turn_off_privacy(
        &mut self,
        conn_id: i32,
        state: Option<PrivacyModeState>,
    ) -> ResultType<()> {
        self.check_off_conn_id(conn_id)?;
        allow_err!(super::win_input::unhook());

        let hide_result = if let Some(mut curtain) = self.curtain.take() {
            curtain.hide()
        } else {
            Ok(())
        };

        if self.conn_id != INVALID_PRIVACY_MODE_CONN_ID {
            if hide_result.is_ok() {
                if let Some(state) = state {
                    allow_err!(super::set_privacy_mode_state(
                        conn_id,
                        state,
                        self.impl_key.clone(),
                        1_000
                    ));
                }
            }
            self.conn_id = INVALID_PRIVACY_MODE_CONN_ID;
        }

        hide_result
    }

    #[inline]
    fn pre_conn_id(&self) -> i32 {
        self.conn_id
    }

    #[inline]
    fn get_impl_key(&self) -> &str {
        &self.impl_key
    }
}

impl PrivacyModeImpl {
    pub fn new(impl_key: &str) -> Self {
        Self {
            impl_key: impl_key.to_owned(),
            conn_id: INVALID_PRIVACY_MODE_CONN_ID,
            curtain: None,
        }
    }
}

impl Drop for PrivacyModeImpl {
    fn drop(&mut self) {
        if self.conn_id != INVALID_PRIVACY_MODE_CONN_ID {
            allow_err!(self.turn_off_privacy(self.conn_id, None));
        }
    }
}
