//! Control flow inside workflows: If / Else / End if and Repeat / End repeat.
use crate::i18n::{t, ts};
use crate::model::ActionStep;

/// Upper bound for one Repeat block, so a typo cannot hang a workflow for hours.
pub const MAX_REPEAT: i32 = 10_000;

/// Conditions an If step can test: (id, English, Turkish).
pub const CONDITIONS: &[(&str, &str, &str)] = &[
    ("window", "A window whose title contains the text is open", "Başlığı metni içeren bir pencere açık"),
    ("front", "The chosen app is in front", "Seçilen uygulama önde"),
    ("clipboard", "The clipboard contains the text", "Pano metni içeriyor"),
    ("variable", "The variable contains the text (empty text: is not empty)", "Değişken metni içeriyor (boş metin: boş değil)"),
    ("file", "The file or folder exists", "Dosya veya klasör var"),
];

pub fn condition_label(id: &str) -> String {
    CONDITIONS.iter().find(|c| c.0 == id).map(|c| t(c.1, c.2).to_string()).unwrap_or_else(|| id.to_string())
}

/// For each step, the index it jumps to: If → its Else or End if, Else → its End if,
/// Repeat → its End repeat, End repeat → its Repeat. Other steps get `None`.
pub fn match_blocks(steps: &[ActionStep]) -> Result<Vec<Option<usize>>, String> {
    let mut jump = vec![None; steps.len()];
    // (index of If or Repeat, index of Else if any)
    let mut open: Vec<(usize, Option<usize>)> = Vec::new();
    for (i, s) in steps.iter().enumerate() {
        match s.kind.as_str() {
            "If" | "Repeat" => open.push((i, None)),
            "Else" => match open.last_mut() {
                Some((start, els)) if steps[*start].kind == "If" && els.is_none() => {
                    jump[*start] = Some(i);
                    *els = Some(i);
                }
                _ => return Err(ts(format!("Step {}: Else without a matching If.", i + 1), format!("Adım {}: Eşleşen Eğer olmadan Değilse.", i + 1))),
            },
            "End if" => match open.pop() {
                Some((start, els)) if steps[start].kind == "If" => {
                    match els {
                        Some(e) => jump[e] = Some(i),
                        None => jump[start] = Some(i),
                    }
                }
                _ => return Err(ts(format!("Step {}: End if without a matching If.", i + 1), format!("Adım {}: Eşleşen Eğer olmadan Eğer sonu.", i + 1))),
            },
            "End repeat" => match open.pop() {
                Some((start, _)) if steps[start].kind == "Repeat" => {
                    jump[start] = Some(i);
                    jump[i] = Some(start);
                }
                _ => return Err(ts(format!("Step {}: End repeat without a matching Repeat.", i + 1), format!("Adım {}: Eşleşen Tekrarla olmadan Tekrar sonu.", i + 1))),
            },
            _ => {}
        }
    }
    if let Some((start, _)) = open.last() {
        let end = if steps[*start].kind == "If" { "End if" } else { "End repeat" };
        return Err(ts(format!("Step {}: {} is not closed; add {end}.", start + 1, steps[*start].kind), format!("Adım {}: {} kapatılmamış; {end} ekleyin.", start + 1, steps[*start].kind)));
    }
    Ok(jump)
}

/// Variable condition: empty text means "has a value".
pub fn variable_matches(value: Option<&str>, needle: &str) -> bool {
    match value {
        None => false,
        Some(v) if needle.is_empty() => !v.trim().is_empty(),
        Some(v) => v.to_lowercase().contains(&needle.to_lowercase()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(kind: &str) -> ActionStep {
        ActionStep::new(kind)
    }

    #[test]
    fn matches_nested_blocks() {
        let steps = vec![s("If"), s("Text"), s("Else"), s("Repeat"), s("Wait"), s("End repeat"), s("End if"), s("Text")];
        let j = match_blocks(&steps).unwrap();
        assert_eq!(j[0], Some(2));
        assert_eq!(j[2], Some(6));
        assert_eq!(j[3], Some(5));
        assert_eq!(j[5], Some(3));
        assert_eq!(j[1], None);
    }

    #[test]
    fn rejects_unbalanced_blocks() {
        assert!(match_blocks(&[s("If"), s("Text")]).is_err());
        assert!(match_blocks(&[s("End if")]).is_err());
        assert!(match_blocks(&[s("Repeat"), s("End if")]).is_err());
        assert!(match_blocks(&[s("If"), s("Else"), s("Else"), s("End if")]).is_err());
    }

    #[test]
    fn variable_condition() {
        assert!(variable_matches(Some("Hello"), "hell"));
        assert!(variable_matches(Some("x"), ""));
        assert!(!variable_matches(Some("  "), ""));
        assert!(!variable_matches(None, ""));
    }
}
