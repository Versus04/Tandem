use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context, bail};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::{CloseHandle, HMODULE, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, BSTR, Interface, PWSTR, factory};

use crate::{Element, Frame, Platform, Rect, WindowId, WindowInfo};

/// Long documents are cut here. The planner never needs a whole file.
const MAX_VALUE_CHARS: usize = 500;

pub struct WindowsPlatform {
    automation: IUIAutomation,
    cache: IUIAutomationCacheRequest,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    winrt_device: IDirect3DDevice,
}

impl WindowsPlatform {
    pub fn new() -> anyhow::Result<Self> {
        unsafe {
            // Without this, element rectangles and frames disagree on scaled displays.
            // It fails if a manifest already set it, which is fine.
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .context("start COM")?;

            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                    .context("start UI Automation")?;
            // Ask for the whole subtree and all properties in one cross-process call.
            // Reading them one at a time is many times slower.
            let cache = automation.CreateCacheRequest()?;
            for property in [
                UIA_NamePropertyId,
                UIA_AutomationIdPropertyId,
                UIA_ControlTypePropertyId,
                UIA_BoundingRectanglePropertyId,
                UIA_IsEnabledPropertyId,
                UIA_IsOffscreenPropertyId,
                UIA_IsPasswordPropertyId,
                UIA_ValueValuePropertyId,
            ] {
                cache.AddProperty(property)?;
            }
            cache.SetTreeScope(TreeScope_Subtree)?;

            let mut device = None;
            let mut context = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .context("create the Direct3D device")?;
            let device = device.context("no Direct3D device")?;
            let dxgi: windows::Win32::Graphics::Dxgi::IDXGIDevice = device.cast()?;
            let winrt_device = CreateDirect3D11DeviceFromDXGIDevice(&dxgi)?.cast()?;

            Ok(Self {
                automation,
                cache,
                device,
                context: context.context("no Direct3D context")?,
                winrt_device,
            })
        }
    }

    fn convert(element: &IUIAutomationElement) -> anyhow::Result<Element> {
        unsafe {
            let rect = element.CachedBoundingRectangle().unwrap_or_default();
            // If the flag cannot be read, assume it is a password field.
            let password = element.CachedIsPassword().map_or(true, |b| b.as_bool());
            let value = if password {
                None
            } else {
                element
                    .GetCachedPropertyValue(UIA_ValueValuePropertyId)
                    .ok()
                    .and_then(|v| BSTR::try_from(&v).ok())
                    .map(|v| text(&v))
                    .filter(|v| !v.is_empty())
                    .map(|v| v.chars().take(MAX_VALUE_CHARS).collect())
            };
            let mut children = Vec::new();
            // A leaf returns a null array, which arrives here as an error.
            if let Ok(list) = element.GetCachedChildren() {
                for i in 0..list.Length()? {
                    children.push(Self::convert(&list.GetElement(i)?)?);
                }
            }
            Ok(Element {
                role: role(element.CachedControlType()?).to_string(),
                name: element.CachedName().map(|s| text(&s)).unwrap_or_default(),
                automation_id: element
                    .CachedAutomationId()
                    .map(|s| text(&s))
                    .unwrap_or_default(),
                rect: to_rect(rect),
                enabled: element.CachedIsEnabled().is_ok_and(|b| b.as_bool()),
                offscreen: element.CachedIsOffscreen().is_ok_and(|b| b.as_bool()),
                password,
                value,
                children,
            })
        }
    }
}

impl Platform for WindowsPlatform {
    fn foreground(&self) -> anyhow::Result<WindowInfo> {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_invalid() {
            bail!("no window has focus");
        }
        Ok(describe(hwnd))
    }

    fn windows(&self) -> anyhow::Result<Vec<WindowInfo>> {
        unsafe extern "system" fn collect(hwnd: HWND, out: LPARAM) -> BOOL {
            let out = unsafe { &mut *(out.0 as *mut Vec<HWND>) };
            out.push(hwnd);
            true.into()
        }
        let mut handles: Vec<HWND> = Vec::new();
        unsafe { EnumWindows(Some(collect), LPARAM(&raw mut handles as isize))? };
        Ok(handles
            .into_iter()
            .filter(|&h| unsafe { IsWindowVisible(h).as_bool() } && !is_cloaked(h))
            .map(describe)
            .filter(|w| !w.title.is_empty())
            .collect())
    }

    fn tree(&self, window: WindowId) -> anyhow::Result<Element> {
        let root = unsafe {
            self.automation
                .ElementFromHandleBuildCache(hwnd(window), &self.cache)
                .context("read the element tree")?
        };
        Self::convert(&root)
    }

    fn capture(&self, window: WindowId) -> anyhow::Result<Frame> {
        let hwnd = hwnd(window);
        if unsafe { IsIconic(hwnd).as_bool() } {
            bail!("the window is minimised, so there is nothing to capture");
        }
        let item: GraphicsCaptureItem = unsafe {
            factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForWindow(hwnd)?
        };
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &self.winrt_device,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            1,
            item.Size()?,
        )?;
        let (tx, rx) = mpsc::channel();
        pool.FrameArrived(&TypedEventHandler::new(move |_, _| {
            let _ = tx.send(());
            Ok(())
        }))?;
        let session = pool.CreateCaptureSession(&item)?;
        let _ = session.SetIsCursorCaptureEnabled(false);
        session.StartCapture()?;
        let result = (|| {
            rx.recv_timeout(Duration::from_secs(3))
                .context("no frame arrived within 3 s")?;
            let frame = pool.TryGetNextFrame()?;
            let access: IDirect3DDxgiInterfaceAccess = frame.Surface()?.cast()?;
            let texture: ID3D11Texture2D = unsafe { access.GetInterface()? };
            let size = frame.ContentSize()?;
            self.read_back(&texture, size.Width as u32, size.Height as u32)
        })();
        let _ = session.Close();
        let _ = pool.Close();
        let (width, height, rgba) = result?;
        Ok(Frame {
            width,
            height,
            rgba,
            bounds: frame_bounds(hwnd)?,
        })
    }
}

impl WindowsPlatform {
    fn read_back(
        &self,
        texture: &ID3D11Texture2D,
        width: u32,
        height: u32,
    ) -> anyhow::Result<(u32, u32, Vec<u8>)> {
        unsafe {
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut desc);
            let (width, height) = (width.min(desc.Width), height.min(desc.Height));
            desc.Usage = D3D11_USAGE_STAGING;
            desc.BindFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            desc.MiscFlags = 0;
            let mut staging = None;
            self.device
                .CreateTexture2D(&desc, None, Some(&mut staging))?;
            let staging = staging.context("no staging texture")?;
            self.context.CopyResource(&staging, texture);

            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let mut rgba = Vec::with_capacity((width * height * 4) as usize);
            for y in 0..height {
                let row = std::slice::from_raw_parts(
                    (mapped.pData as *const u8).add((y * mapped.RowPitch) as usize),
                    (width * 4) as usize,
                );
                for px in row.as_chunks::<4>().0 {
                    rgba.extend_from_slice(&[px[2], px[1], px[0], 255]);
                }
            }
            self.context.Unmap(&staging, 0);
            Ok((width, height, rgba))
        }
    }
}

fn text(s: &BSTR) -> String {
    String::from_utf16_lossy(s)
}

fn hwnd(window: WindowId) -> HWND {
    HWND(window.0 as *mut _)
}

fn to_rect(r: RECT) -> Rect {
    Rect {
        x: r.left,
        y: r.top,
        width: r.right - r.left,
        height: r.bottom - r.top,
    }
}

/// The visible window without its drop shadow, which is what the captured frame shows.
fn frame_bounds(hwnd: HWND) -> anyhow::Result<Rect> {
    let mut r = RECT::default();
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut r).cast(),
            size_of::<RECT>() as u32,
        )?
    };
    Ok(to_rect(r))
}

/// Suspended store apps stay "visible" but cloaked.
fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    let ok = unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4) };
    ok.is_ok() && cloaked != 0
}

fn describe(hwnd: HWND) -> WindowInfo {
    let mut title = [0u16; 512];
    let len = unsafe { GetWindowTextW(hwnd, &mut title) } as usize;
    WindowInfo {
        id: WindowId(hwnd.0 as isize),
        title: String::from_utf16_lossy(&title[..len]),
        process: process_name(hwnd).unwrap_or_default(),
    }
}

fn process_name(hwnd: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut len = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(process);
        ok.ok()?;
        let path = String::from_utf16_lossy(&buffer[..len as usize]);
        path.rsplit('\\').next().map(str::to_string)
    }
}

fn role(id: UIA_CONTROLTYPE_ID) -> &'static str {
    const NAMES: [&str; 41] = [
        "Button",
        "Calendar",
        "CheckBox",
        "ComboBox",
        "Edit",
        "Hyperlink",
        "Image",
        "ListItem",
        "List",
        "Menu",
        "MenuBar",
        "MenuItem",
        "ProgressBar",
        "RadioButton",
        "ScrollBar",
        "Slider",
        "Spinner",
        "StatusBar",
        "Tab",
        "TabItem",
        "Text",
        "ToolBar",
        "ToolTip",
        "Tree",
        "TreeItem",
        "Custom",
        "Group",
        "Thumb",
        "DataGrid",
        "DataItem",
        "Document",
        "SplitButton",
        "Window",
        "Pane",
        "Header",
        "HeaderItem",
        "Table",
        "TitleBar",
        "Separator",
        "SemanticZoom",
        "AppBar",
    ];
    usize::try_from(id.0 - UIA_ButtonControlTypeId.0)
        .ok()
        .and_then(|i| NAMES.get(i).copied())
        .unwrap_or("Unknown")
}

pub(crate) fn keep_frame_active(window: WindowId) {
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{DefWindowProcW, WM_NCACTIVATE};

    unsafe extern "system" fn hook(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        // SAFETY: Windows passes valid arguments, and they are handed on unchanged.
        unsafe {
            let result = DefSubclassProc(window, message, wparam, lparam);
            if message == WM_NCACTIVATE && wparam.0 == 0 {
                // The app has seen the real change. Only the drawing says active.
                DefWindowProcW(window, WM_NCACTIVATE, WPARAM(1), lparam);
            }
            result
        }
    }

    let window = HWND(window.0 as _);
    // SAFETY: `hook` lives as long as the program. Windows drops it with the window.
    unsafe {
        let _ = SetWindowSubclass(window, Some(hook), 1, 0);
        DefWindowProcW(window, WM_NCACTIVATE, WPARAM(1), LPARAM(0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_names_match_the_ids() {
        assert_eq!(role(UIA_ButtonControlTypeId), "Button");
        assert_eq!(role(UIA_EditControlTypeId), "Edit");
        assert_eq!(role(UIA_DocumentControlTypeId), "Document");
        assert_eq!(role(UIA_WindowControlTypeId), "Window");
        assert_eq!(role(UIA_AppBarControlTypeId), "AppBar");
        assert_eq!(role(UIA_CONTROLTYPE_ID(1)), "Unknown");
    }
}
