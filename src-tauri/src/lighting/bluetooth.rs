use windows::{
    core::GUID,
    Devices::Bluetooth::{
        BluetoothAddressType, BluetoothCacheMode, BluetoothLEDevice,
        GenericAttributeProfile::{
            GattCharacteristic, GattCharacteristicProperties, GattCommunicationStatus,
            GattDeviceService, GattOpenStatus, GattSharingMode, GattWriteOption,
        },
    },
    Storage::Streams::DataWriter,
};

pub struct Lamp {
    _device: BluetoothLEDevice,
    _service: GattDeviceService,
    characteristic: GattCharacteristic,
    option: GattWriteOption,
}

impl Lamp {
    pub async fn connect(
        address: u64,
        address_type: Option<BluetoothAddressType>,
    ) -> Result<Self, String> {
        let connect = async {
            let operation = match address_type {
                Some(kind) => BluetoothLEDevice::FromBluetoothAddressWithBluetoothAddressTypeAsync(
                    address, kind,
                ),
                None => BluetoothLEDevice::FromBluetoothAddressAsync(address),
            }
            .map_err(|error| format!("Opening Bluetooth device: {error}"))?;
            let device = operation.await.map_err(|error| {
                // Windows hands back nothing, with a "success" code, for a
                // light it cannot see.
                if error.code().is_ok() {
                    "Light not found. Check it is switched on and in range".to_string()
                } else {
                    format!("Opening Bluetooth device: {error}")
                }
            })?;
            let services = device
                .GetGattServicesForUuidWithCacheModeAsync(
                    GUID::from_u128(0x0000fff0_0000_1000_8000_00805f9b34fb),
                    BluetoothCacheMode::Uncached,
                )
                .map_err(|error| format!("Querying RGB service FFF0: {error}"))?
                .await
                .map_err(|error| format!("Querying RGB service FFF0: {error}"))?;
            check_status(
                "RGB service FFF0",
                services.Status().map_err(|error| error.to_string())?,
            )?;
            let services = {
                let view = services.Services().map_err(|error| error.to_string())?;
                let count = view.Size().map_err(|error| error.to_string())?;
                (0..count)
                    .map(|index| view.GetAt(index))
                    .collect::<windows::core::Result<Vec<_>>>()
                    .map_err(|error| error.to_string())?
            };
            if services.is_empty() {
                return Err("Device does not expose the supported RGB service FFF0".into());
            }
            let mut query_error = None;
            for service in services {
                let (service, chars) = match rgb_characteristics(service).await {
                    Ok(connection) => connection,
                    Err(error) => {
                        query_error = Some(error);
                        continue;
                    }
                };
                for characteristic in chars {
                    let props = characteristic
                        .CharacteristicProperties()
                        .map_err(|error| error.to_string())?;
                    if props.contains(GattCharacteristicProperties::Write)
                        || props.contains(GattCharacteristicProperties::WriteWithoutResponse)
                    {
                        let option =
                            if props.contains(GattCharacteristicProperties::WriteWithoutResponse) {
                                GattWriteOption::WriteWithoutResponse
                            } else {
                                GattWriteOption::WriteWithResponse
                            };
                        return Ok(Self {
                            _device: device,
                            _service: service,
                            characteristic,
                            option,
                        });
                    }
                }
            }
            Err(query_error
                .unwrap_or_else(|| "Device has no writable RGB characteristic FFF3".into()))
        };
        tokio::time::timeout(std::time::Duration::from_secs(8), connect)
            .await
            .map_err(|_| "Bluetooth connection timed out".to_string())?
    }

    pub async fn send(&self, rgb: [u8; 3]) -> Result<(), String> {
        let send = async {
            let operation = {
                let writer = DataWriter::new()?;
                writer.WriteBytes(&[0x7e, 0, 5, 3, rgb[0], rgb[1], rgb[2], 0, 0xef])?;
                self.characteristic
                    .WriteValueWithOptionAsync(&writer.DetachBuffer()?, self.option)?
            };
            operation.await
        };
        let result = tokio::time::timeout(std::time::Duration::from_secs(2), send)
            .await
            .map_err(|_| "Bluetooth RGB write timed out".to_owned())?
            .map_err(|err| err.to_string())?;
        check_status("RGB write", result)
    }
}

fn check_status(stage: &str, status: GattCommunicationStatus) -> Result<(), String> {
    if status == GattCommunicationStatus::Success {
        return Ok(());
    }
    let detail = match status {
        GattCommunicationStatus::Unreachable => "Device is unreachable",
        GattCommunicationStatus::AccessDenied => "Windows denied access",
        GattCommunicationStatus::ProtocolError => "Device reported a GATT protocol error",
        _ => return Err(format!("{stage}: GATT status {}", status.0)),
    };
    Err(format!("{stage}: {detail}"))
}

async fn rgb_characteristics(
    mut service: GattDeviceService,
) -> Result<(GattDeviceService, Vec<GattCharacteristic>), String> {
    let query = |service: &GattDeviceService| {
        service.GetCharacteristicsForUuidWithCacheModeAsync(
            GUID::from_u128(0x0000fff3_0000_1000_8000_00805f9b34fb),
            BluetoothCacheMode::Uncached,
        )
    };
    let describe =
        |error: windows::core::Error| format!("Querying RGB characteristic FFF3: {error}");
    let mut result = query(&service).map_err(describe)?.await.map_err(describe)?;
    if result.Status().map_err(describe)? == GattCommunicationStatus::AccessDenied {
        let opened = service
            .OpenAsync(GattSharingMode::SharedReadAndWrite)
            .map_err(describe)?
            .await
            .map_err(describe)?;
        match opened {
            GattOpenStatus::Success => {}
            GattOpenStatus::AlreadyOpened
                if service.SharingMode().map_err(describe)?
                    == GattSharingMode::SharedReadAndWrite => {}
            GattOpenStatus::AlreadyOpened => {
                let id = service.DeviceId().map_err(describe)?;
                drop(service);
                service = GattDeviceService::FromIdWithSharingModeAsync(
                    &id,
                    GattSharingMode::SharedReadAndWrite,
                )
                .map_err(describe)?
                .await
                .map_err(describe)?;
            }
            GattOpenStatus::SharingViolation => {
                return Err(
                    "Bluetooth RGB service is in use by another app. Close it to reconnect.".into(),
                );
            }
            GattOpenStatus::AccessDenied => {
                return Err("Windows denied access to the Bluetooth RGB service".into());
            }
            _ => {
                return Err(format!(
                    "Opening Bluetooth RGB service for writes returned status {}",
                    opened.0
                ))
            }
        }
        result = query(&service).map_err(describe)?.await.map_err(describe)?;
    }
    check_status(
        "RGB characteristic FFF3",
        result.Status().map_err(describe)?,
    )?;
    let characteristics = result
        .Characteristics()
        .map_err(describe)?
        .into_iter()
        .collect();
    Ok((service, characteristics))
}

fn supported_name(name: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    ["bledom", "ledble", "lotus"]
        .iter()
        .any(|hint| name.contains(hint))
}

type Seen = std::collections::BTreeMap<u64, (std::time::Instant, Option<BluetoothAddressType>)>;

pub struct Discovery {
    watcher: windows::Devices::Bluetooth::Advertisement::BluetoothLEAdvertisementWatcher,
    token: i64,
    seen: std::sync::Arc<parking_lot::Mutex<Seen>>,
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
                    seen.insert(
                        address,
                        (std::time::Instant::now(), args.BluetoothAddressType().ok()),
                    );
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

    pub fn address_type(&self, address: u64) -> Option<BluetoothAddressType> {
        self.seen.lock().get(&address).and_then(|(_, kind)| *kind)
    }

    pub fn addresses(&self) -> Vec<u64> {
        let mut seen = self.seen.lock();
        seen.retain(|_, (time, _)| time.elapsed() < std::time::Duration::from_secs(30));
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
