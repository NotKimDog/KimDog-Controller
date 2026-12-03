use windows::{
    core::GUID,
    Devices::Bluetooth::{
        BluetoothCacheMode, BluetoothLEDevice,
        GenericAttributeProfile::{
            GattCharacteristic, GattCharacteristicProperties, GattCommunicationStatus,
            GattDeviceService, GattWriteOption,
        },
    },
    Storage::Streams::DataWriter,
};

pub struct Lamp {
    _device: BluetoothLEDevice,
    _service: GattDeviceService,
    characteristic: GattCharacteristic,
}

impl Lamp {
    pub async fn connect(address: u64) -> Result<Self, String> {
        let connect = async {
            let device = BluetoothLEDevice::FromBluetoothAddressAsync(address)?.await?;
            let services = device
                .GetGattServicesForUuidWithCacheModeAsync(
                    GUID::from_u128(0x0000fff0_0000_1000_8000_00805f9b34fb),
                    BluetoothCacheMode::Uncached,
                )?
                .await?;
            let service = services.Services()?.GetAt(0)?;
            let chars = service
                .GetCharacteristicsForUuidWithCacheModeAsync(
                    GUID::from_u128(0x0000fff3_0000_1000_8000_00805f9b34fb),
                    BluetoothCacheMode::Uncached,
                )?
                .await?;
            let characteristic = chars.Characteristics()?.GetAt(0)?;
            let props = characteristic.CharacteristicProperties()?;
            if !props.contains(GattCharacteristicProperties::Write)
                && !props.contains(GattCharacteristicProperties::WriteWithoutResponse)
            {
                return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                    0x80004001u32 as i32,
                )));
            }
            Ok::<_, windows::core::Error>(Self {
                _device: device,
                _service: service,
                characteristic,
            })
        };
        tokio::time::timeout(std::time::Duration::from_secs(6), connect)
            .await
            .map_err(|_| "Bluetooth connection timed out".to_string())?
            .map_err(|err| err.to_string())
    }

    pub async fn send(&self, rgb: [u8; 3]) -> Result<(), String> {
        let send = async {
            let operation = {
                let writer = DataWriter::new()?;
                writer.WriteBytes(&[0x7e, 0, 5, 3, rgb[0], rgb[1], rgb[2], 0, 0xef])?;
                let p = self.characteristic.CharacteristicProperties()?;
                let option = if p.contains(GattCharacteristicProperties::WriteWithoutResponse) {
                    GattWriteOption::WriteWithoutResponse
                } else {
                    GattWriteOption::WriteWithResponse
                };
                self.characteristic
                    .WriteValueWithOptionAsync(&writer.DetachBuffer()?, option)?
            };
            operation.await
        };
        let result = tokio::time::timeout(std::time::Duration::from_secs(2), send)
            .await
            .map_err(|_| "Bluetooth RGB write timed out".to_owned())?
            .map_err(|err| err.to_string())?;
        if result == GattCommunicationStatus::Success {
            Ok(())
        } else {
            Err(format!("Bluetooth returned status {}", result.0))
        }
    }
}

fn supported_name(name: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    ["bledom", "ledble", "lotus"]
        .iter()
        .any(|hint| name.contains(hint))
}

pub struct Discovery {
    watcher: windows::Devices::Bluetooth::Advertisement::BluetoothLEAdvertisementWatcher,
    token: i64,
    seen: std::sync::Arc<parking_lot::Mutex<std::collections::BTreeMap<u64, std::time::Instant>>>,
}

impl Discovery {
    pub fn start() -> windows::core::Result<Self> {
        use windows::{
            Devices::Bluetooth::Advertisement::{
                BluetoothLEAdvertisementReceivedEventArgs, BluetoothLEAdvertisementWatcher,
                BluetoothLEScanningMode,
            },
            Foundation::TypedEventHandler,
        };
        let watcher = BluetoothLEAdvertisementWatcher::new()?;
        watcher.SetScanningMode(BluetoothLEScanningMode::Active)?;
        let seen = std::sync::Arc::new(parking_lot::Mutex::new(std::collections::BTreeMap::new()));
        let received = seen.clone();
        let token = watcher.Received(&TypedEventHandler::<
            BluetoothLEAdvertisementWatcher,
            BluetoothLEAdvertisementReceivedEventArgs,
        >::new(move |_, args| {
            let Some(args) = args.as_ref() else {
                return Ok(());
            };
            let name = args.Advertisement()?.LocalName()?.to_string_lossy();
            if supported_name(&name) {
                let address = args.BluetoothAddress()?;
                let mut seen = received.lock();
                if address != 0 && (seen.len() < 48 || seen.contains_key(&address)) {
                    seen.insert(address, std::time::Instant::now());
                }
            }
            Ok(())
        }))?;
        watcher.Start()?;
        Ok(Self {
            watcher,
            token,
            seen,
        })
    }

    pub fn addresses(&self) -> Vec<u64> {
        let mut seen = self.seen.lock();
        seen.retain(|_, time| time.elapsed() < std::time::Duration::from_secs(30));
        seen.keys().copied().collect()
    }
}

impl Drop for Discovery {
    fn drop(&mut self) {
        let _ = self.watcher.Stop();
        let _ = self.watcher.RemoveReceived(self.token);
    }
}

pub async fn windows_connected_lights() -> Vec<u64> {
    use windows::Devices::{Bluetooth::BluetoothConnectionStatus, Enumeration::DeviceInformation};
    let discover = async {
        let selector = BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(
            BluetoothConnectionStatus::Connected,
        )?;
        let devices = DeviceInformation::FindAllAsyncAqsFilter(&selector)?.await?;
        let mut addresses = Vec::new();
        for index in 0..devices.Size()?.min(128) {
            let device = devices.GetAt(index)?;
            if !supported_name(&device.Name()?.to_string_lossy()) {
                continue;
            }
            if let Ok(ble) = BluetoothLEDevice::FromIdAsync(&device.Id()?)?.await {
                if let Ok(address) = ble.BluetoothAddress() {
                    if address != 0 {
                        addresses.push(address);
                    }
                }
            }
        }
        Ok::<_, windows::core::Error>(addresses)
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), discover)
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default()
}
