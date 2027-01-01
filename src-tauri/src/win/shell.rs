//! Moves one item to the Recycle Bin through the shell. If Windows would delete
//! it for good instead, the move is stopped and the item stays.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use windows::core::{implement, Ref, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::E_ABORT;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{
    FileOperation, IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem, SHCreateItemFromParsingName,
    FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SIGDN_FILESYSPATH,
};

/// Set on a delete that will go to the Recycle Bin.
const TSF_DELETE_RECYCLE_IF_POSSIBLE: u32 = 0x80;

#[implement(IFileOperationProgressSink)]
struct Watch {
    /// Where the bin put it.
    held: Arc<Mutex<Option<PathBuf>>>,
}

#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for Watch_Impl {
    fn PreDeleteItem(&self, flags: u32, _item: Ref<IShellItem>) -> windows::core::Result<()> {
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE == 0 {
            return Err(E_ABORT.into());
        }
        Ok(())
    }

    fn PostDeleteItem(&self, _flags: u32, _item: Ref<IShellItem>, result: HRESULT, held: Ref<IShellItem>) -> windows::core::Result<()> {
        if let (true, Some(held)) = (result.is_ok(), held.as_ref()) {
            // SAFETY: the shell returns a string it allocated, freed here.
            unsafe {
                let text = held.GetDisplayName(SIGDN_FILESYSPATH)?;
                *self.held.lock().unwrap() = text.to_string().ok().map(PathBuf::from);
                CoTaskMemFree(Some(text.0 as _));
            }
        }
        Ok(())
    }

    fn StartOperations(&self) -> windows::core::Result<()> { Ok(()) }
    fn FinishOperations(&self, _: HRESULT) -> windows::core::Result<()> { Ok(()) }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> windows::core::Result<()> { Ok(()) }
    fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> windows::core::Result<()> { Ok(()) }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> windows::core::Result<()> { Ok(()) }
    fn PostMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> windows::core::Result<()> { Ok(()) }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> windows::core::Result<()> { Ok(()) }
    fn PostCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> windows::core::Result<()> { Ok(()) }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> windows::core::Result<()> { Ok(()) }
    fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<IShellItem>) -> windows::core::Result<()> { Ok(()) }
    fn UpdateProgress(&self, _: u32, _: u32) -> windows::core::Result<()> { Ok(()) }
    fn ResetTimer(&self) -> windows::core::Result<()> { Ok(()) }
    fn PauseTimer(&self) -> windows::core::Result<()> { Ok(()) }
    fn ResumeTimer(&self) -> windows::core::Result<()> { Ok(()) }
}

fn delete(path: &Path, held: Arc<Mutex<Option<PathBuf>>>) -> windows::core::Result<bool> {
    // SAFETY: ordinary COM calls, made on the thread that initialised COM.
    unsafe {
        let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        // No windows and no questions; recycle, and stop at the first failure.
        operation.SetOperationFlags(FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT)?;
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
        let watch: IFileOperationProgressSink = Watch { held }.into();
        operation.DeleteItem(&item, &watch)?;
        operation.PerformOperations()?;
        Ok(!operation.GetAnyOperationsAborted()?.as_bool())
    }
}

/// Returns where the item is held in the bin.
pub fn recycle(path: &Path) -> io::Result<Option<PathBuf>> {
    let path = path.to_path_buf();
    // Its own thread, so COM is set up the way the shell wants it.
    std::thread::spawn(move || {
        let held = Arc::new(Mutex::new(None));
        // SAFETY: paired with CoUninitialize below, after every COM object is dropped.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().map_err(io::Error::other)? };
        let done = delete(&path, held.clone());
        unsafe { CoUninitialize() };
        let finished = done.map_err(|e| io::Error::other(e.message()))?;
        if !finished || std::fs::symlink_metadata(&path).is_ok() {
            return Err(io::Error::other("Windows left it where it was"));
        }
        let held = held.lock().unwrap().take();
        Ok(held)
    })
    .join()
    .map_err(|_| io::Error::other("the Recycle Bin did not answer"))?
}
