// SPDX-License-Identifier: MIT
//! Optional Xbox-mode sign-in fallback. Never stores a password or elevates.
//! The regular shortcut is authoritative, including Tray only and Off.
use windows::{
    core::{BSTR, Interface, VARIANT},
    Win32::System::{
        Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
        TaskScheduler::{
            IExecAction, ITaskFolder, ITaskService, TaskScheduler,
            TASK_CREATE, TASK_LOGON_INTERACTIVE_TOKEN,
        },
    },
};
use crate::store::Res;
const ARG: &str = "--xbox-signin";
extern "C" { fn oa_user_sid(buf: *mut u16, capacity: u32) -> i32; }

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn definition(sid: &str, exe: &str) -> String {
    let path = xml(exe);
    format!(r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Description>OpenASHA sign-in for Xbox mode. Managed in OpenASHA Settings.</Description></RegistrationInfo>
<Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{sid}</UserId><Delay>PT8S</Delay></LogonTrigger></Triggers>
<Principals><Principal id="Listener"><UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit></Settings>
<Actions Context="Listener"><Exec><Command>{path}</Command><Arguments>{ARG}</Arguments></Exec></Actions></Task>"#)
}

fn user_sid() -> Res<String> {
    let mut buf = [0u16; 192];
    let n = unsafe { oa_user_sid(buf.as_mut_ptr(), buf.len() as u32) };
    if n <= 0 { return Err("Cannot identify this Windows account.".into()); }
    String::from_utf16(&buf[..n as usize]).map_err(|e| e.to_string())
}

unsafe fn ours(folder: &ITaskFolder, name: &BSTR, exe: &str) -> windows::core::Result<Option<bool>> {
    let task = match folder.GetTask(name) {
        Ok(task) => task,
        Err(e) if e.code().0 as u32 == 0x80070002 => return Ok(None),
        Err(e) => return Err(e),
    };
    let actions = task.Definition()?.Actions()?;
    let mut count = 0;
    actions.Count(&mut count)?;
    let action: IExecAction = actions.get_Item(1)?.cast()?;
    let mut path = BSTR::new();
    let mut args = BSTR::new();
    action.Path(&mut path)?;
    action.Arguments(&mut args)?;
    if count != 1 || !path.to_string().eq_ignore_ascii_case(exe)
        || args.to_string() != ARG {
        return Err(windows::core::Error::new(windows::Win32::Foundation::E_ACCESSDENIED,
            "A different sign-in task uses that name. No changes made."));
    }
    Ok(Some(task.Enabled()?.as_bool()))
}

// None inspects the registration. A change is only made from the Settings page.
pub fn task(change: Option<bool>) -> Res<bool> {
    let sid = user_sid()?;
    let name = BSTR::from(format!("OpenASHA Native - {sid}"));
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let path = exe.to_str().ok_or("Unsupported app path.")?;
    let run = || -> windows::core::Result<bool> { unsafe {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let empty = VARIANT::default();
        service.Connect(&empty, &empty, &empty, &empty)?;
        let folder = service.GetFolder(&BSTR::from("\\"))?;
        let state = ours(&folder, &name, path)?;
        match change {
            None => return Ok(state.unwrap_or(false)),
            Some(true) if state.is_none() => {
                let doc = BSTR::from(definition(&sid, path));
                let user = VARIANT::from(BSTR::from(sid.as_str()));
                folder.RegisterTask(&name, &doc, TASK_CREATE.0, &user, &empty,
                                    TASK_LOGON_INTERACTIVE_TOKEN, &empty)?;
            }
            Some(true) if state == Some(false) => {
                folder.GetTask(&name)?.SetEnabled(windows::Win32::Foundation::VARIANT_TRUE)?;
            }
            Some(false) if state.is_some() => folder.DeleteTask(&name, 0)?,
            _ => {}
        }
        Ok(ours(&folder, &name, path)?.unwrap_or(false))
    }};
    run().map_err(|e| format!("Xbox sign-in task: {e}"))
}
