//! Flags workflow steps that can delete data, reach the network or change the system,
//! so AI-made plans are not saved without a look at them.
use crate::i18n::t;
use crate::model::ActionStep;

const DELETE: &[&str] = &["remove-item", "del ", "erase ", "rd ", "rmdir", "rm ", "rm -", "format-volume", "clear-content", "clear-recyclebin", "cipher /w", "diskpart", "shred"];
const NETWORK: &[&str] = &["invoke-webrequest", "invoke-restmethod", "iwr ", "irm ", "curl", "wget", "net.webclient", "start-bitstransfer", "http://", "https://", "ftp", "send-mailmessage", "ssh ", "scp "];
const SYSTEM: &[&str] = &["reg add", "reg delete", "set-itemproperty", "new-itemproperty", "hklm:", "hkcu:", "stop-process", "taskkill", "shutdown", "restart-computer", "stop-computer", "set-executionpolicy", "bcdedit", "netsh", "sc ", "schtasks", "sudo ", "chmod", "chown", "systemctl"];

/// Plain-language reasons why a step deserves a second look.
pub fn step_risks(s: &ActionStep) -> Vec<&'static str> {
    let mut out = Vec::new();
    match s.kind.as_str() {
        "PowerShell" | "Terminal (cmd)" => {
            let cmd = format!("{} ", s.text.to_lowercase());
            out.push(t("runs a command", "komut çalıştırır"));
            if DELETE.iter().any(|p| cmd.contains(p)) {
                out.push(t("can delete files", "dosya silebilir"));
            }
            if NETWORK.iter().any(|p| cmd.contains(p)) {
                out.push(t("uses the network", "ağa erişir"));
            }
            if SYSTEM.iter().any(|p| cmd.contains(p)) {
                out.push(t("changes system settings or processes", "sistem ayarlarını veya işlemleri değiştirir"));
            }
        }
        "Move file" => out.push(t("moves a file", "dosya taşır")),
        "Write file" if !s.append => out.push(t("overwrites a file", "dosyanın üzerine yazar")),
        "System" if matches!(s.text.as_str(), "shutdown" | "restart" | "close-apps") => out.push(t("closes apps or the computer", "uygulamaları veya bilgisayarı kapatır")),
        "Window action" if s.text == "close" => out.push(t("closes a window", "pencere kapatır")),
        _ => {}
    }
    out
}

/// (step number, reasons) for every step with a risk.
pub fn plan_risks(steps: &[ActionStep]) -> Vec<(usize, Vec<&'static str>)> {
    steps.iter().enumerate().map(|(i, s)| (i + 1, step_risks(s))).filter(|(_, r)| !r.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(kind: &str, text: &str) -> ActionStep {
        ActionStep { text: text.into(), ..ActionStep::new(kind) }
    }

    #[test]
    fn flags_risky_steps() {
        let del = step_risks(&cmd("PowerShell", "Remove-Item C:\\temp\\* -Recurse"));
        assert_eq!(del.len(), 2);
        let net = step_risks(&cmd("Terminal (cmd)", "curl https://example.com -o a.zip"));
        assert_eq!(net.len(), 2);
        assert_eq!(step_risks(&cmd("PowerShell", "Get-Date")).len(), 1);
        assert!(step_risks(&cmd("Text", "rm -rf /")).is_empty());
        let append = ActionStep { append: true, ..cmd("Write file", "x") };
        assert!(step_risks(&append).is_empty());
        assert_eq!(step_risks(&cmd("Write file", "x")).len(), 1);
        assert_eq!(plan_risks(&[cmd("Text", "a"), cmd("Move file", "b")]), vec![(2, vec![step_risks(&cmd("Move file", "b"))[0]])]);
    }
}
