use meada_core::RegexPostProcess;

use crate::config::ResolvedRegexGroup;
use crate::scripts;

pub fn builtin_groups() -> Vec<ResolvedRegexGroup> {
    vec![
        group(
            "credit_card",
            "CREDIT_CARD",
            r"\b(?:\d[ -]*?){13,19}\b",
            None,
        ),
        group(
            "email",
            "EMAIL",
            r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b",
            None,
        ),
        group("url", "URL", r#"https?://[^\s<>"{}|\\^`\[\]]+"#, None),
        group(
            "ip_address",
            "IP_ADDRESS",
            r"\b(?:(?:25[0-5]|2[0-4]\d|[01]?\d\d?)\.){3}(?:25[0-5]|2[0-4]\d|[01]?\d\d?)\b|\b(?:[0-9a-fA-F]{1,4}:){2,7}[0-9a-fA-F]{1,4}\b",
            None,
        ),
        group(
            "mac_address",
            "MAC_ADDRESS",
            r"\b(?:[0-9A-Fa-f]{2}[:-]){5}[0-9A-Fa-f]{2}\b",
            None,
        ),
        group(
            "money",
            "MONEY",
            r"(?:R\$\s?\d{1,3}(?:\.\d{3})*(?:,\d{2})?|\$\s?\d{1,3}(?:,\d{3})*(?:\.\d{2})?)",
            None,
        ),
        group(
            "bitcoin",
            "BITCOIN",
            r"\b(?:bc1[a-z0-9]{25,87}|[13][a-km-zA-HJ-NP-Z1-9]{25,34})\b",
            None,
        ),
        group(
            "ethereum",
            "ETHEREUM",
            r"\b0x[a-fA-F0-9]{40}\b",
            None,
        ),
        group(
            "monero",
            "MONERO",
            r"\b(?:4[0-9AB][1-9A-HJ-NP-Za-km-z]{93}|[48][0-9AB][1-9A-HJ-NP-Za-km-z]{94})\b",
            None,
        ),
        group(
            "ripple",
            "RIPPLE",
            r"\br[rR][1-9A-HJ-NP-Za-km-z]{24,34}\b",
            None,
        ),
        group(
            "cpf",
            "CPF",
            r"\b\d{3}\.?\d{3}\.?\d{3}-?\d{2}\b",
            Some(RegexPostProcess::embedded("cpf.ts", scripts::CPF)),
        ),
        group(
            "cnpj",
            "CNPJ",
            r"\b\d{2}\.?\d{3}\.?\d{3}/?\d{4}-?\d{2}\b",
            Some(RegexPostProcess::embedded("cnpj.ts", scripts::CNPJ)),
        ),
        group(
            "telefone",
            "TELEFONE",
            r"\b(?:\+?55\s?)?(?:\(?\d{2}\)?\s?)?(?:9\s?)?\d{4}[-\s]?\d{4}\b",
            Some(RegexPostProcess::embedded("telefone.ts", scripts::TELEFONE)),
        ),
        group(
            "cep",
            "CEP",
            r"\b\d{5}-?\d{3}\b",
            Some(RegexPostProcess::embedded("cep.ts", scripts::CEP)),
        ),
        group(
            "rg",
            "RG",
            r"\b\d{1,2}\.?\d{3}\.?\d{3}-?[0-9Xx]\b",
            None,
        ),
    ]
}

fn group(
    id: &str,
    label: &str,
    pattern: &str,
    post_process: Option<RegexPostProcess>,
) -> ResolvedRegexGroup {
    ResolvedRegexGroup {
        id: id.to_string(),
        group: label.to_string(),
        pattern: pattern.to_string(),
        post_process,
    }
}
