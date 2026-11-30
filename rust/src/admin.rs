//! Optional elevated start. Windows blocks input from a normal process to apps that run
//! as administrator; a scheduled task with the highest run level starts Makro+ elevated
//! at sign-in without a UAC prompt each time.
pub const TASK: &str = "MakroPlus Admin";

/// Quote a value for a single-quoted PowerShell string.
#[cfg_attr(not(windows), allow(dead_code))]
fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// PowerShell that registers the task for `user` to start `exe --tray` at sign-in.
/// No time limit: the default task limit would stop Makro+ after three days.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn register_script(exe: &str, user: &str) -> String {
    format!(
        "$a=New-ScheduledTaskAction -Execute {exe} -Argument '--tray'; \
         $t=New-ScheduledTaskTrigger -AtLogOn -User {user}; \
         $s=New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -MultipleInstances IgnoreNew; \
         $p=New-ScheduledTaskPrincipal -UserId {user} -RunLevel Highest -LogonType Interactive; \
         Register-ScheduledTask -TaskName {task} -Action $a -Trigger $t -Settings $s -Principal $p -Force | Out-Null",
        exe = ps_quote(exe),
        user = ps_quote(user),
        task = ps_quote(TASK),
    )
}

#[cfg(windows)]
pub fn is_elevated() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut e = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut len = 0u32;
        let ok = GetTokenInformation(token, TokenElevation, &mut e as *mut _ as *mut _, std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut len) != 0;
        CloseHandle(token);
        ok && e.TokenIsElevated != 0
    }
}

#[cfg(windows)]
pub fn task_exists() -> bool {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    crate::apps::hidden_command(&format!("{root}\\System32\\schtasks.exe"))
        .args(["/query", "/tn", TASK])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Run a PowerShell script elevated (one UAC prompt) and wait for it.
#[cfg(windows)]
fn run_elevated(script: &str) -> Result<(), String> {
    let utf16: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let encoded = crate::win::b64_encode(&utf16);
    let outer = format!("try {{ $p=Start-Process powershell.exe -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile','-NonInteractive','-EncodedCommand','{encoded}'; exit $p.ExitCode }} catch {{ exit 1223 }}");
    let (code, out) = crate::actions::run_powershell(&outer, &|| false)?;
    match code {
        0 => Ok(()),
        1223 => Err(crate::i18n::t("Administrator permission was not given.", "Yönetici izni verilmedi.").into()),
        _ => Err(format!("exit {code}: {}", crate::model::short(&out, 200))),
    }
}

/// Create or remove the elevated sign-in task.
#[cfg(windows)]
pub fn set_task(on: bool) -> Result<(), String> {
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?.display().to_string();
        let user = format!("{}\\{}", std::env::var("USERDOMAIN").unwrap_or_default(), std::env::var("USERNAME").unwrap_or_default());
        run_elevated(&register_script(&exe, &user))?;
        // The normal autostart entry would start a second, unelevated copy first.
        let _ = crate::installer::set_autostart(false, std::path::Path::new(&exe));
        Ok(())
    } else {
        run_elevated(&format!("Unregister-ScheduledTask -TaskName {} -Confirm:$false", ps_quote(TASK)))
    }
}

/// Start an elevated copy that takes over once this one exits.
#[cfg(windows)]
pub fn restart_elevated() -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?.display().to_string();
    let args = format!("--wait-pid {}", std::process::id());
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), crate::win::wide("runas").as_ptr(), crate::win::wide(&exe).as_ptr(), crate::win::wide(&args).as_ptr(), std::ptr::null(), SW_SHOWNORMAL) };
    if r as isize > 32 {
        Ok(())
    } else {
        Err(crate::i18n::t("Administrator permission was not given.", "Yönetici izni verilmedi.").into())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn quotes_task_script() {
        let s = super::register_script(r"C:\Users\O'Neil\MakroPlus.exe", r"PC\O'Neil");
        assert!(s.contains(r"-Execute 'C:\Users\O''Neil\MakroPlus.exe'"));
        assert!(s.contains(r"-UserId 'PC\O''Neil' -RunLevel Highest"));
        assert!(s.contains("ExecutionTimeLimit ([TimeSpan]::Zero)"));
        assert!(s.contains("-TaskName 'MakroPlus Admin'"));
    }
}
