//! Windows installation on clean exit. The staged file is held read-only
//! from verification through CreateProcess. Navigation never supplies a path.
use crate::{
    profile,
    updates::{Offer, Policy, Version},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, Read},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{SystemTime, UNIX_EPOCH},
};
use windows::{
    Win32::{
        Foundation::{HANDLE, HWND},
        Security::{Cryptography::*, WinTrust::*},
        Storage::FileSystem::*,
    },
    core::{HSTRING, PCWSTR, w},
};

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}
fn require(ok: bool) -> io::Result<()> {
    if ok { Ok(()) } else { Err(invalid()) }
}

fn digest(file: &mut File) -> io::Result<[u8; 32]> {
    struct Hash(BCRYPT_HASH_HANDLE);
    impl Drop for Hash {
        fn drop(&mut self) {
            unsafe {
                let _ = BCryptDestroyHash(self.0);
            }
        }
    }
    let mut result = [0; 32];
    unsafe {
        let mut raw = BCRYPT_HASH_HANDLE::default();
        BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut raw, None, None, 0)
            .ok()
            .map_err(io::Error::other)?;
        let hash = Hash(raw);
        let mut buffer = [0; 32768];
        loop {
            let n = file.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            BCryptHashData(hash.0, &buffer[..n], 0)
                .ok()
                .map_err(io::Error::other)?;
        }
        BCryptFinishHash(hash.0, &mut result, 0)
            .ok()
            .map_err(io::Error::other)?;
    }
    Ok(result)
}

fn signer(path: &Path, file: &File) -> io::Result<Vec<u8>> {
    let name = HSTRING::from(path);
    let mut subject = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(name.as_ptr()),
        hFile: HANDLE(file.as_raw_handle()),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_WHOLECHAIN,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 {
            pFile: &mut subject,
        },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT | WTD_DISABLE_MD2_MD4,
        ..Default::default()
    };
    // Read the leaf of the chain Windows actually verified. Never accept
    // another certificate bundled in the file or a matching display name.
    unsafe {
        let mut policy = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let verify = WinVerifyTrust(HWND(-1isize as _), &mut policy, (&raw mut data).cast());
        let result = (|| {
            require(verify == 0 && !data.hWVTStateData.is_invalid())?;
            let state = WTHelperProvDataFromStateData(data.hWVTStateData);
            require(!state.is_null())?;
            let chain = WTHelperGetProvSignerFromChain(state, 0, false, 0);
            require(!chain.is_null())?;
            let provider = WTHelperGetProvCertFromChain(chain, 0)
                .as_ref()
                .ok_or_else(invalid)?;
            let cert = provider.pCert.as_ref().ok_or_else(invalid)?;
            require(!cert.pbCertEncoded.is_null() && (1..=65536).contains(&cert.cbCertEncoded))?;
            Ok(
                std::slice::from_raw_parts(cert.pbCertEncoded, cert.cbCertEncoded as usize)
                    .to_vec(),
            )
        })();
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(HWND(-1isize as _), &mut policy, (&raw mut data).cast());
        result
    }
}

fn check_product(path: &Path, version: Version) -> io::Result<()> {
    let name = HSTRING::from(path);
    unsafe {
        let len = GetFileVersionInfoSizeW(&name, None);
        require((1..=1024 * 1024).contains(&len))?;
        let mut info = vec![0u32; (len as usize).div_ceil(4)];
        GetFileVersionInfoW(&name, None, len, info.as_mut_ptr().cast())
            .map_err(io::Error::other)?;
        let block = info.as_ptr().cast();
        let mut ptr = std::ptr::null_mut();
        let mut size = 0;
        require(
            VerQueryValueW(block, w!("\\VarFileInfo\\Translation"), &mut ptr, &mut size).as_bool()
                && !ptr.is_null()
                && size >= 4,
        )?;
        let translation = std::slice::from_raw_parts(ptr.cast::<u16>(), 2);
        for (key, expected) in [
            ("OriginalFilename", "TeaTab-Setup.exe"),
            ("ProductVersion", &version.to_string()),
        ] {
            let query = HSTRING::from(format!(
                "\\StringFileInfo\\{:04x}{:04x}\\{key}",
                translation[0], translation[1]
            ));
            require(
                VerQueryValueW(block, &query, &mut ptr, &mut size).as_bool()
                    && !ptr.is_null()
                    && (1..=128).contains(&size),
            )?;
            let text = std::slice::from_raw_parts(ptr.cast::<u16>(), size as usize);
            require(text.iter().copied().eq(expected.encode_utf16().chain([0])))?;
        }
    }
    Ok(())
}

fn open_locked(path: &Path, directory: bool) -> io::Result<File> {
    let flags = FILE_FLAG_OPEN_REPARSE_POINT.0
        | if directory {
            FILE_FLAG_BACKUP_SEMANTICS.0
        } else {
            0
        };
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(flags)
        .share_mode(if directory { 3 } else { 1 })
        .open(path)?;
    let meta = file.metadata()?;
    require(
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 && meta.is_dir() == directory,
    )?;
    Ok(file)
}

const STAGE: &str = "TeaTab.Update";
const SETUP: &str = "TeaTab-Setup.exe";
const REQUESTED: &str = "pending.txt";

fn installed() -> io::Result<PathBuf> {
    let exe = env::current_exe()?;
    let home = exe.parent().ok_or_else(invalid)?;
    require(
        exe.file_name().is_some_and(|n| n == "TeaTab.exe")
            && home.join("TeaTab.signed").is_file()
            && home.join("unins000.exe").is_file(),
    )?;
    Ok(home.to_path_buf())
}

struct Folder {
    home: PathBuf,
    _base: File,
    _folder: File,
    _exclusive: File,
}

impl Folder {
    fn claim(home: PathBuf) -> io::Result<Self> {
        let base = open_locked(&home, true)?;
        let dir = home.join(STAGE);
        if let Err(e) = fs::create_dir(&dir)
            && e.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(e);
        }
        let folder = open_locked(&dir, true)?;
        let exclusive = profile::lock(&dir, "owner.lock")?;
        Ok(Self {
            home,
            _base: base,
            _folder: folder,
            _exclusive: exclusive,
        })
    }

    fn path(&self, name: &str) -> PathBuf {
        self.home.join(STAGE).join(name)
    }
}

struct Ready {
    folder: Folder,
    file: Option<File>,
    version: Version,
    launched: bool,
}

impl Drop for Ready {
    fn drop(&mut self) {
        if !self.launched {
            drop(self.file.take());
            let _ = fs::remove_file(self.folder.path(SETUP));
        }
    }
}

impl Ready {
    fn prepare(offer: Offer, cancelled: &AtomicBool, consent: Option<&Path>) -> io::Result<Self> {
        let active =
            || require(!cancelled.load(Ordering::Acquire) && consent.is_none_or(Policy::allowed));
        active()?;
        require(offer.installable())?;
        let folder = Folder::claim(installed()?)?;
        let current = folder.home.join("TeaTab.exe");
        let identity = signer(&current, &open_locked(&current, false)?)?;
        crate::app::trace_state(0, "installed signature verified");
        active()?;
        let path = folder.path(SETUP);
        let mut output = File::create_new(&path)?;
        let mut ready = Self {
            folder,
            file: None,
            version: offer.version,
            launched: false,
        };
        let download =
            crate::https::installer(offer, crate::updates::Transfer(&mut output, cancelled))
                .and_then(|()| output.sync_all());
        drop(output);
        download?;
        active()?;
        let mut file = open_locked(&path, false)?;
        let size = file.metadata()?.len();
        require(size == offer.size && offer.matches(size, digest(&mut file)?))?;
        crate::app::trace_state(0, "update digest verified");
        require(signer(&path, &file)? == identity)?;
        crate::app::trace_state(0, "update signer verified");
        check_product(&path, offer.version)?;
        active()?;
        ready.file = Some(file);
        Ok(ready)
    }

    fn launch(mut self) -> io::Result<()> {
        let exe = self.folder.path(SETUP);
        require(installed()? == self.folder.home && self.version.newer())?;
        profile::replace_bytes(
            &self.folder.home.join(STAGE),
            REQUESTED,
            self.version.to_string().as_bytes(),
        )?;
        // Inno waits for all windows and never closes an application.
        // The install location comes from this running binary, not the feed.
        Command::new(exe)
            .current_dir(&self.folder.home)
            .args([
                "/VERYSILENT",
                "/NORESTART",
                "/NOCLOSEAPPLICATIONS",
                "/SUPPRESSMSGBOXES",
                "/TeaTabUpdate=1",
            ])
            .arg(format!(
                "/DIR={}",
                self.folder.home.to_str().ok_or_else(invalid)?
            ))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        self.launched = true;
        Ok(())
    }
}

#[derive(Default)]
pub struct Install {
    pub available: bool,
    pub policy: Policy,
    pub failed: bool,
    pub automatic_check: bool,
    downloading: Option<Receiver<io::Result<Ready>>>,
    ready: Option<Ready>,
    automatic_download: bool,
    cancelled: Arc<AtomicBool>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl Install {
    pub fn init(dir: &Path) -> Self {
        let Ok(home) = installed() else {
            return Self::default();
        };
        let mut state = Self {
            available: true,
            policy: Policy::read(dir).unwrap_or_default(),
            ..Default::default()
        };
        // Never execute an old staging file. A crash, failed install or other
        // open instance requires a new verified transfer before another try.
        if home.join(STAGE).is_dir()
            && let Ok(folder) = Folder::claim(home)
        {
            let _ = fs::remove_file(folder.path(SETUP));
            if let Ok(mut marker) = open_locked(&folder.path(REQUESTED), false) {
                let mut bytes = [0; 64];
                let target = marker
                    .read(&mut bytes)
                    .ok()
                    .and_then(|n| std::str::from_utf8(&bytes[..n]).ok())
                    .and_then(Version::parse);
                state.failed = target.is_none_or(Version::newer);
                drop(marker);
                let _ = fs::remove_file(folder.path(REQUESTED));
            }
        }
        state
    }

    pub fn daily(&mut self, dir: &Path) -> bool {
        let now = now();
        self.available
            && !self.failed
            && self.policy.due(now)
            && self.policy.change(dir, true, now).is_ok()
    }

    pub fn toggle(&mut self, dir: &Path) -> io::Result<()> {
        require(self.available)?;
        self.policy.change(dir, !self.policy.automatic, now())?;
        if !self.policy.automatic && self.automatic_download {
            self.cancel();
        }
        Ok(())
    }

    pub fn busy(&self) -> bool {
        self.downloading.is_some()
    }
    pub fn staged(&self) -> bool {
        self.ready.is_some()
    }

    pub fn cancel(&mut self) {
        self.cancelled.store(true, Ordering::Release);
        self.ready = None;
        self.failed = false;
    }

    pub fn start(&mut self, offer: Offer, automatic: bool, dir: &Path) {
        if !self.available || !offer.installable() || self.busy() || self.staged() {
            return;
        }
        self.failed = false;
        self.automatic_download = automatic;
        self.cancelled = Arc::default();
        let stop = Arc::clone(&self.cancelled);
        let consent = automatic.then(|| dir.to_path_buf());
        let (tx, rx) = mpsc::channel();
        let result = std::thread::Builder::new()
            .name("TeaTab installer".into())
            .spawn(move || {
                let _ = tx.send(Ready::prepare(offer, &stop, consent.as_deref()));
            });
        drop(result);
        self.downloading = Some(rx);
    }

    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.downloading else {
            return false;
        };
        self.ready = match rx.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Ok(Ok(ready)) => Some(ready),
            _ => None,
        };
        if self.cancelled.load(Ordering::Acquire) {
            self.ready = None;
            self.downloading = None;
            return false;
        }
        self.failed = self.ready.is_none();
        self.downloading = None;
        true
    }

    pub fn finish(&mut self, dir: &Path) -> io::Result<()> {
        if let Some(ready) = self.ready.take() {
            if self.automatic_download && !Policy::read(dir)?.automatic {
                return Ok(());
            }
            ready.launch()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verified_download_cannot_be_swapped_and_cancellation_removes_it() {
        use windows::Win32::System::Com::CoCreateGuid;
        let root =
            std::env::temp_dir().join(format!("TeaTab-{:?}", unsafe { CoCreateGuid().unwrap() }));
        fs::create_dir(&root).unwrap();
        let folder = Folder::claim(root.clone()).unwrap();
        assert!(Folder::claim(root.clone()).is_err());
        let path = folder.path(SETUP);
        fs::write(&path, b"abc").unwrap();
        let mut file = open_locked(&path, false).unwrap();
        let hash = digest(&mut file).unwrap();
        assert_eq!(
            hash.iter().map(|b| format!("{b:02x}")).collect::<String>(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(signer(&path, &file).is_err());
        let mut install = Install {
            ready: Some(Ready {
                folder,
                file: Some(file),
                version: Version::parse("0.3.0").unwrap(),
                launched: false,
            }),
            ..Default::default()
        };
        assert!(fs::write(&path, "rewrite").is_err());
        assert!(fs::remove_file(&path).is_err());
        install.cancel();
        assert!(!path.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "Live GitHub release test, run explicitly in TestInstall.ps1"]
    fn download_pinned_stable_for_compatibility() {
        let path = PathBuf::from(env::var_os("TEATAB_COMPAT_SETUP").unwrap());
        let offer = Offer {
            version: Version::parse("0.2.0").unwrap(),
            size: 5298937,
            digest: None,
        };
        let mut file = File::create_new(&path).unwrap();
        crate::https::installer(offer, &mut file).unwrap();
        file.sync_all().unwrap();
        drop(file);
        let mut file = open_locked(&path, false).unwrap();
        assert_eq!(file.metadata().unwrap().len(), offer.size);
        assert_eq!(
            digest(&mut file)
                .unwrap()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>(),
            "f601c192a8097d21abaf09b0296212038c50701cc1b1731cd936b6576589d5a5"
        );
        assert!(
            signer(&path, &file).is_err(),
            "Unsigned release must not pass publisher verification"
        );
    }
}
