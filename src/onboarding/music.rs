//! A single, non-looping local recording. Dropping it ends playback, including on skip.
pub const DURATION: f64 = 20.;
const RECORDING: &[u8] = include_bytes!("../../assets/intro/first-light.wav");

#[cfg(target_os = "macos")]
pub struct Music(objc2::rc::Retained<objc2_app_kit::NSSound>);

#[cfg(target_os = "macos")]
impl Music {
    pub fn play() -> Option<Self> {
        use objc2::AnyThread;
        use objc2_app_kit::NSSound;
        let data = objc2_foundation::NSData::with_bytes(RECORDING);
        let sound = NSSound::initWithData(NSSound::alloc(), &data)?;
        sound.play().then_some(Self(sound))
    }

    pub fn fade(&self, level: f32) {
        self.0.setVolume(level);
    }
}

#[cfg(target_os = "macos")]
impl Drop for Music {
    fn drop(&mut self) {
        self.0.stop();
    }
}

#[cfg(target_os = "windows")]
pub struct Music;

#[cfg(target_os = "windows")]
impl Music {
    pub fn play() -> Option<Self> {
        use windows_sys::Win32::Media::Audio::*;
        // SND_MEMORY needs the complete WAV to outlive asynchronous playback.
        let started = unsafe {
            PlaySoundW(
                RECORDING.as_ptr().cast(),
                std::ptr::null_mut(),
                SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
            )
        };
        (started != 0).then_some(Self)
    }
}

#[cfg(target_os = "windows")]
impl Drop for Music {
    fn drop(&mut self) {
        // A null sound stops this process's PlaySound without touching system volume.
        unsafe {
            windows_sys::Win32::Media::Audio::PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0);
        }
    }
}
