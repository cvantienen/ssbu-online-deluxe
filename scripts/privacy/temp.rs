use core::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

use smallvec::{smallvec, SmallVec};

const API_VERSION: u32 = 2;
const MAX_NUM_CONNECTED_STATIONS: usize = 8;

#[repr(C)]
struct ConnectedStationHandle {
    _private: [u8; 0],
}

#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkInterfaceType {
    Invalid = 0,
    Wifi = 1,
    Ethernet = 2,
    Emulated = 3,
}

impl NetworkInterfaceType {
    pub fn from_u32(value: u32) -> Self {
        match value {
            1 => Self::Wifi,
            2 => Self::Ethernet,
            _ => Self::Invalid,
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NetworkStability {
    Stable = 0,
    Inconsistent = 1,
    Unstable = 2,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionChangedEvent {
    StationConnected = 0,
    StationDisconnected = 1,
}

type FfiConnectionChangedCallback =
    unsafe extern "C" fn(ConnectionChangedEvent, *const ConnectedStationHandle, usize);
type FfiDataSendHook = unsafe extern "C" fn(*const ConnectedStationHandle, *mut u8, usize);
type FfiDataReceivedHook = unsafe extern "C" fn(*const ConnectedStationHandle, *const u8, usize);

pub type ConnectionChangedCallback = fn(ConnectionChangedEvent, ConnectedStation, usize);
pub type DataSendHook = fn(ConnectedStation, &mut [u8]);
pub type DataReceivedHook = fn(ConnectedStation, &[u8]);

static CONNECTION_CHANGED_CALLBACK: AtomicUsize = AtomicUsize::new(0);
static DATA_SEND_HOOK: AtomicUsize = AtomicUsize::new(0);
static DATA_RECEIVED_HOOK: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" {
    fn ssbu_pia_manager_api_version() -> u32;
    fn ssbu_pia_manager_install();
    fn ssbu_pia_manager_setup_dummy_connection(num_dummies: usize);

    //manager functions
    fn ssbu_pia_manager_is_connected() -> bool;
    fn ssbu_pia_manager_get_num_connected_stations() -> usize;
    fn ssbu_pia_manager_get_rtt(out_rtt: *mut u64) -> bool;
    fn ssbu_pia_manager_get_network_stability() -> NetworkStability;
    fn ssbu_pia_manager_is_enabled() -> bool;
    fn ssbu_pia_manager_set_enabled(enabled: bool);
    fn ssbu_pia_manager_register_station_connection_changed_callback(
        callback: Option<FfiConnectionChangedCallback>,
    );
    fn ssbu_pia_manager_register_station_data_send_hook(hook: Option<FfiDataSendHook>);
    fn ssbu_pia_manager_register_station_data_received_hook(hook: Option<FfiDataReceivedHook>);
    fn ssbu_pia_manager_get_connected_station(index: usize) -> *const ConnectedStationHandle;
    fn ssbu_pia_manager_get_connected_stations(
        out_stations: *mut *const ConnectedStationHandle,
        max_len: usize,
    ) -> usize;
    fn ssbu_pia_manager_release_connected_station(station: *const ConnectedStationHandle);

    //connected station functions
    fn ssbu_pia_manager_connected_station_get_id(station: *const ConnectedStationHandle) -> i64;
    fn ssbu_pia_manager_connected_station_get_network_interface_type(
        station: *const ConnectedStationHandle,
    ) -> NetworkInterfaceType;
    fn ssbu_pia_manager_connected_station_get_rtt(
        station: *const ConnectedStationHandle,
        out_rtt: *mut u64,
    ) -> bool;
    fn ssbu_pia_manager_connected_station_get_network_stability(
        station: *const ConnectedStationHandle,
    ) -> NetworkStability;
    fn ssbu_pia_manager_connected_station_is_modded(station: *const ConnectedStationHandle)
        -> bool;
    fn ssbu_pia_manager_connected_station_get_main_account_name(
        station: *const ConnectedStationHandle,
        out_ptr: *mut *const u8,
        out_len: *mut usize,
    ) -> bool;
}

pub struct ConnectedStation {
    raw: *const ConnectedStationHandle,
}

impl ConnectedStation {
    unsafe fn from_raw_owned(raw: *const ConnectedStationHandle) -> Option<Self> {
        if raw.is_null() {
            return None;
        }

        Some(Self { raw })
    }

    pub fn as_ptr(&self) -> *const c_void {
        self.raw.cast()
    }

    pub fn get_id(&self) -> u64 {
        unsafe { ssbu_pia_manager_connected_station_get_id(self.raw) as u64 }
    }

    pub fn get_network_interface_type(&self) -> NetworkInterfaceType {
        unsafe { ssbu_pia_manager_connected_station_get_network_interface_type(self.raw) }
    }

    pub fn get_rtt(&self) -> Option<u64> {
        let mut rtt = 0_u64;
        let has_rtt = unsafe { ssbu_pia_manager_connected_station_get_rtt(self.raw, &mut rtt) };
        if has_rtt {
            Some(rtt)
        } else {
            None
        }
    }

    pub fn get_network_stability(&self) -> NetworkStability {
        unsafe { ssbu_pia_manager_connected_station_get_network_stability(self.raw) }
    }

    pub fn get_main_account_name(&self) -> Option<&str> {
        let mut ptr = core::ptr::null();
        let mut len = 0_usize;
        let has_name = unsafe {
            ssbu_pia_manager_connected_station_get_main_account_name(self.raw, &mut ptr, &mut len)
        };
        if !has_name || ptr.is_null() {
            return None;
        }

        let bytes = unsafe { core::slice::from_raw_parts(ptr, len) };
        core::str::from_utf8(bytes).ok()
    }

    pub fn is_modded(&self) -> bool {
        unsafe { ssbu_pia_manager_connected_station_is_modded(self.raw) }
    }
}

impl Drop for ConnectedStation {
    fn drop(&mut self) {
        unsafe { ssbu_pia_manager_release_connected_station(self.raw) }
    }
}

pub struct StationConnectionManager {
    _private: [u8; 0],
}

impl StationConnectionManager {
    pub fn is_enabled() -> bool {
        unsafe { ssbu_pia_manager_is_enabled() }
    }

    pub fn set_enabled(enabled: bool) {
        unsafe { ssbu_pia_manager_set_enabled(enabled) }
    }

    pub fn register_station_connection_changed_callback(callback: ConnectionChangedCallback) {
        CONNECTION_CHANGED_CALLBACK.store(callback as usize, Ordering::Release);
        unsafe {
            ssbu_pia_manager_register_station_connection_changed_callback(Some(
                station_connection_changed_callback_trampoline,
            ))
        }
    }

    pub fn clear_station_connection_changed_callback() {
        CONNECTION_CHANGED_CALLBACK.store(0, Ordering::Release);
        unsafe { ssbu_pia_manager_register_station_connection_changed_callback(None) }
    }

    pub fn register_station_data_send_hook(hook: DataSendHook) {
        DATA_SEND_HOOK.store(hook as usize, Ordering::Release);
        unsafe {
            ssbu_pia_manager_register_station_data_send_hook(Some(
                station_data_send_hook_trampoline,
            ))
        }
    }

    pub fn clear_station_data_send_hook() {
        DATA_SEND_HOOK.store(0, Ordering::Release);
        unsafe { ssbu_pia_manager_register_station_data_send_hook(None) }
    }

    pub fn register_station_data_received_hook(hook: DataReceivedHook) {
        DATA_RECEIVED_HOOK.store(hook as usize, Ordering::Release);
        unsafe {
            ssbu_pia_manager_register_station_data_received_hook(Some(
                station_data_received_hook_trampoline,
            ))
        }
    }

    pub fn clear_station_data_received_hook() {
        DATA_RECEIVED_HOOK.store(0, Ordering::Release);
        unsafe { ssbu_pia_manager_register_station_data_received_hook(None) }
    }

    pub fn is_connected() -> bool {
        unsafe { ssbu_pia_manager_is_connected() }
    }

    pub fn num_connected_stations() -> usize {
        unsafe { ssbu_pia_manager_get_num_connected_stations() }
    }

    pub fn get_rtt() -> Option<u64> {
        let mut rtt = 0_u64;
        let has_rtt = unsafe { ssbu_pia_manager_get_rtt(&mut rtt) };
        if has_rtt {
            Some(rtt)
        } else {
            None
        }
    }

    pub fn get_network_stability() -> NetworkStability {
        unsafe { ssbu_pia_manager_get_network_stability() }
    }

    pub fn get_connected_station(index: usize) -> Option<ConnectedStation> {
        let station = unsafe { ssbu_pia_manager_get_connected_station(index) };
        unsafe { ConnectedStation::from_raw_owned(station) }
    }

    pub fn get_connected_stations() -> SmallVec<[ConnectedStation; 8]> {
        let mut raw_stations: SmallVec<[*const ConnectedStationHandle; 8]> =
            smallvec![core::ptr::null(); MAX_NUM_CONNECTED_STATIONS];
        let num_written = unsafe {
            ssbu_pia_manager_get_connected_stations(raw_stations.as_mut_ptr(), raw_stations.len())
        };

        raw_stations
            .into_iter()
            .take(num_written)
            .filter_map(|raw| unsafe { ConnectedStation::from_raw_owned(raw) })
            .collect()
    }

    pub fn example_scan_connected_stations() {
        println!(
        "is_enabled={} is_connected={} num_connected_stations={} rtt={:?} network_stability={:?}",
        StationConnectionManager::is_enabled(),
        StationConnectionManager::is_connected(),
        StationConnectionManager::num_connected_stations(),
        StationConnectionManager::get_rtt(),
        StationConnectionManager::get_network_stability()
    );

        for (index, station) in StationConnectionManager::get_connected_stations()
            .into_iter()
            .enumerate()
        {
            let station_ptr = station.as_ptr();
            let station_rtt = station.get_rtt();
            let station_stability = station.get_network_stability();
            let station_is_modded = station.is_modded();
            let station_account_name = station.get_main_account_name();
            println!(
            "station[{index}] ptr={station_ptr:p} account_name={station_account_name:?} rtt={station_rtt:?} network_stability={station_stability:?} is_modded={station_is_modded}"
        );
        }
    }
}

unsafe extern "C" fn station_connection_changed_callback_trampoline(
    event: ConnectionChangedEvent,
    station: *const ConnectedStationHandle,
    num_connected: usize,
) {
    let callback_raw = CONNECTION_CHANGED_CALLBACK.load(Ordering::Acquire);
    if callback_raw == 0 {
        return;
    }
    let callback: ConnectionChangedCallback = core::mem::transmute(callback_raw);
    let Some(station) = ConnectedStation::from_raw_owned(station) else {
        return;
    };

    callback(event, station, num_connected);
}

unsafe extern "C" fn station_data_send_hook_trampoline(
    station: *const ConnectedStationHandle,
    data: *mut u8,
    len: usize,
) {
    let hook_raw = DATA_SEND_HOOK.load(Ordering::Acquire);
    if hook_raw == 0 {
        return;
    }
    let hook: DataSendHook = core::mem::transmute(hook_raw);
    let Some(station) = ConnectedStation::from_raw_owned(station) else {
        return;
    };

    if len == 0 {
        let mut empty: [u8; 0] = [];
        hook(station, &mut empty);
        return;
    }
    if data.is_null() {
        return;
    }

    let payload = core::slice::from_raw_parts_mut(data, len);
    hook(station, payload);
}

unsafe extern "C" fn station_data_received_hook_trampoline(
    station: *const ConnectedStationHandle,
    data: *const u8,
    len: usize,
) {
    let hook_raw = DATA_RECEIVED_HOOK.load(Ordering::Acquire);
    if hook_raw == 0 {
        return;
    }
    let hook: DataReceivedHook = core::mem::transmute(hook_raw);
    let Some(station) = ConnectedStation::from_raw_owned(station) else {
        return;
    };

    if len == 0 {
        let empty: [u8; 0] = [];
        hook(station, &empty);
        return;
    }
    if data.is_null() {
        return;
    }

    let payload = core::slice::from_raw_parts(data, len);
    hook(station, payload);
}

pub fn setup_dummy_connection(num_dummies: usize) {
    unsafe {
        ssbu_pia_manager_setup_dummy_connection(num_dummies);
    }
}

pub fn install() {
    let plugin_api_version = unsafe { ssbu_pia_manager_api_version() };
    assert_eq!(API_VERSION, plugin_api_version);

    unsafe {
        ssbu_pia_manager_install();
    }
}