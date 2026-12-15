//! Source-linked engineering claims and their dependencies.
//!
//! A graph records what a design assumes and where that assumption came from. Validation of
//! this graph checks its structure only; it does not certify a source, a measurement or a solid.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

const MAX_NODES: usize = 100_000;
const MAX_EDGES: usize = 1_000_000;
const MAX_TEXT: usize = 4096;
pub const MAX_SOURCE_BYTES: usize = 4 << 20;
pub const MAX_TOTAL_SOURCE_BYTES: usize = 8 << 20;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcePayload {
    pub encoding: SourceEncoding,
    pub data: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceEncoding {
    Utf8,
    Base64,
}

impl SourcePayload {
    /// Decode a bounded source payload. Base64 must be canonical RFC 4648 with required padding.
    pub fn decode(&self) -> Result<Vec<u8>, String> {
        match &self.encoding {
            SourceEncoding::Utf8 => {
                if self.data.len() > MAX_SOURCE_BYTES {
                    return Err("source exceeds per-source byte limit".into());
                }
                Ok(self.data.as_bytes().to_vec())
            }
            SourceEncoding::Base64 => decode_base64(&self.data),
        }
    }
}

fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let bytes = input.as_bytes();
    if bytes.len() % 4 != 0 {
        return Err("base64 source must use complete padded quartets".into());
    }
    if bytes.len() > MAX_SOURCE_BYTES.div_ceil(3) * 4 {
        return Err("source exceeds per-source byte limit".into());
    }
    let padding = bytes.iter().rev().take_while(|&&byte| byte == b'=').count();
    if padding > 2 {
        return Err("invalid base64 padding".into());
    }
    let decoded_len = (bytes.len() / 4).saturating_mul(3).saturating_sub(padding);
    if decoded_len > MAX_SOURCE_BYTES {
        return Err("source exceeds per-source byte limit".into());
    }
    let mut decoded = Vec::with_capacity(decoded_len);
    for (index, quartet) in bytes.chunks_exact(4).enumerate() {
        let last = index + 1 == bytes.len() / 4;
        let a = b64_value(quartet[0]).ok_or("invalid base64 character")? as u32;
        let b = b64_value(quartet[1]).ok_or("invalid base64 character")? as u32;
        let c = if quartet[2] == b'=' { 0 } else { b64_value(quartet[2]).ok_or("invalid base64 character")? as u32 };
        let d = if quartet[3] == b'=' { 0 } else { b64_value(quartet[3]).ok_or("invalid base64 character")? as u32 };
        let pad2 = quartet[2] == b'=' && quartet[3] == b'=';
        let pad1 = quartet[2] != b'=' && quartet[3] == b'=';
        if quartet[2] == b'=' && !pad2 || quartet[3] == b'=' && !pad1 && !pad2 || (!last && (pad1 || pad2)) {
            return Err("invalid base64 padding".into());
        }
        if pad2 && b & 0x0f != 0 || pad1 && c & 0x03 != 0 {
            return Err("non-canonical base64 trailing bits".into());
        }
        let triple = (a << 18) | (b << 12) | (c << 6) | d;
        decoded.push((triple >> 16) as u8);
        if !pad2 {
            decoded.push((triple >> 8) as u8);
        }
        if !pad1 && !pad2 {
            decoded.push(triple as u8);
        }
    }
    if decoded.len() != decoded_len {
        return Err("invalid base64 payload length".into());
    }
    Ok(decoded)
}

fn b64_value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub id: String,
    /// Digest of the original bytes, recorded by the importer.
    pub sha256: String,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceRef {
    pub source: String,
    /// Page, region, path ID, measurement record or another source-local locator.
    pub locator: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    Observed,
    Derived,
    Hypothesis,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Claim {
    pub id: String,
    pub subject: String,
    pub property: String,
    pub basis: Basis,
    /// A closed range, when this is a numeric claim. Unknown is `None`, not zero.
    pub range: Option<[f64; 2]>,
    pub unit: Option<String>,
    pub evidence: Vec<EvidenceRef>,
    /// IDs of claims used to derive or constrain this claim.
    pub depends_on: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceGraph {
    pub sources: Vec<Source>,
    pub claims: Vec<Claim>,
}

fn valid_text(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= MAX_TEXT
}

impl EvidenceGraph {
    /// Check references, ranges, resource bounds and cycles without treating claims as facts.
    pub fn validate(&self) -> Result<(), String> {
        if self.sources.len().saturating_add(self.claims.len()) > MAX_NODES {
            return Err("evidence graph exceeds node limit".into());
        }
        let mut sources = BTreeSet::new();
        for source in &self.sources {
            if !valid_text(&source.id)
                || !valid_text(&source.description)
                || source.sha256.len() != 64
                || !source.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err(format!("invalid source {:?}", source.id));
            }
            if !sources.insert(source.id.as_str()) {
                return Err(format!("duplicate source {:?}", source.id));
            }
        }
        let mut claims = BTreeMap::new();
        let mut edges = 0usize;
        for claim in &self.claims {
            if !valid_text(&claim.id) || !valid_text(&claim.subject) || !valid_text(&claim.property) {
                return Err(format!("invalid claim {:?}", claim.id));
            }
            if let Some([lo, hi]) = claim.range {
                if !lo.is_finite() || !hi.is_finite() || lo > hi || !claim.unit.as_deref().is_some_and(valid_text) {
                    return Err(format!("invalid range or unit for {:?}", claim.id));
                }
            }
            if claim.unit.as_deref().is_some_and(|unit| !valid_text(unit)) {
                return Err(format!("invalid unit for {:?}", claim.id));
            }
            if claim.basis == Basis::Observed && claim.evidence.is_empty() {
                return Err(format!("observed claim {:?} has no source", claim.id));
            }
            for evidence in &claim.evidence {
                if !sources.contains(evidence.source.as_str()) || !valid_text(&evidence.locator) {
                    return Err(format!("invalid evidence for {:?}", claim.id));
                }
            }
            edges = edges.saturating_add(claim.depends_on.len()).saturating_add(claim.evidence.len());
            if edges > MAX_EDGES {
                return Err("evidence graph exceeds edge limit".into());
            }
            if claims.insert(claim.id.as_str(), claim).is_some() {
                return Err(format!("duplicate claim {:?}", claim.id));
            }
        }
        // Kahn's algorithm avoids recursion on hostile, deep input.
        let mut degree = BTreeMap::new();
        let mut children: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (id, claim) in &claims {
            let mut unique = BTreeSet::new();
            for dep in &claim.depends_on {
                if !claims.contains_key(dep.as_str()) || !unique.insert(dep.as_str()) {
                    return Err(format!("missing or duplicate dependency {dep:?} for {id:?}"));
                }
                children.entry(dep).or_default().push(id);
            }
            degree.insert(*id, unique.len());
        }
        let mut ready: Vec<&str> = degree.iter().filter_map(|(id, n)| (*n == 0).then_some(*id)).collect();
        let mut visited = 0;
        while let Some(id) = ready.pop() {
            visited += 1;
            if let Some(next) = children.get(id) {
                for child in next {
                    if let Some(n) = degree.get_mut(child) {
                        *n -= 1;
                        if *n == 0 {
                            ready.push(child);
                        }
                    }
                }
            }
        }
        if visited != claims.len() {
            return Err("claim dependency cycle".into());
        }
        Ok(())
    }

    /// Verify a source's exact bytes against its recorded digest. This does not verify that a
    /// source-local locator is meaningful or that a claim matches a CAD model.
    pub fn verify_source_bytes(&self, source_id: &str, bytes: &[u8]) -> Result<(), String> {
        use sha2::Digest as _;
        let source = self.sources.iter().find(|source| source.id == source_id).ok_or_else(|| format!("unknown source {source_id:?}"))?;
        let actual = format!("{:x}", sha2::Sha256::digest(bytes));
        if source.sha256.eq_ignore_ascii_case(&actual) { Ok(()) } else { Err(format!("source {source_id:?} SHA-256 mismatch")) }
    }

    /// Verify exactly one supplied encoded payload for every source within byte caps.
    pub fn verify_source_payloads(&self, payloads: &BTreeMap<String, SourcePayload>) -> Result<usize, String> {
        if payloads.len() != self.sources.len() {
            return Err("source_bytes must contain exactly one entry for every graph source".into());
        }
        let mut total = 0usize;
        for source in &self.sources {
            let payload = payloads.get(&source.id).ok_or_else(|| format!("missing bytes for source {:?}", source.id))?;
            let bytes = payload.decode().map_err(|error| format!("source {:?}: {error}", source.id))?;
            total = total.saturating_add(bytes.len());
            if total > MAX_TOTAL_SOURCE_BYTES {
                return Err("source payloads exceed total byte limit".into());
            }
            self.verify_source_bytes(&source.id, &bytes)?;
        }
        Ok(total)
    }

    /// Return the changed claim and all transitively dependent claims in sorted order.
    pub fn affected(&self, id: &str) -> Result<Vec<String>, String> {
        self.validate()?;
        if !self.claims.iter().any(|claim| claim.id == id) {
            return Err(format!("unknown claim {id:?}"));
        }
        let mut reverse: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for claim in &self.claims {
            for dep in &claim.depends_on {
                reverse.entry(dep).or_default().push(&claim.id);
            }
        }
        let mut found = BTreeSet::new();
        let mut queue = vec![id];
        while let Some(current) = queue.pop() {
            if found.insert(current) {
                if let Some(children) = reverse.get(current) {
                    queue.extend(children);
                }
            }
        }
        Ok(found.into_iter().map(str::to_owned).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claim(id: &str, deps: &[&str]) -> Claim {
        Claim {
            id: id.into(),
            subject: "housing".into(),
            property: id.into(),
            basis: Basis::Derived,
            range: None,
            unit: None,
            evidence: vec![],
            depends_on: deps.iter().map(|s| (*s).into()).collect(),
        }
    }

    #[test]
    fn affected_follows_dependencies_and_excludes_unrelated_claims() {
        let graph = EvidenceGraph {
            sources: vec![],
            claims: vec![claim("width", &[]), claim("boss", &["width"]), claim("clearance", &["boss"]), claim("unrelated", &[])],
        };
        assert_eq!(graph.affected("width").unwrap(), ["boss", "clearance", "width"]);
    }

    #[test]
    fn invalid_graphs_do_not_become_evidence() {
        let mut graph = EvidenceGraph { sources: vec![], claims: vec![claim("a", &["b"]), claim("b", &["a"])] };
        assert!(graph.validate().unwrap_err().contains("cycle"));
        graph.claims[1].depends_on.clear();
        graph.claims[0].range = Some([2.0, 1.0]);
        graph.claims[0].unit = Some("mm".into());
        assert!(graph.validate().unwrap_err().contains("range"));
        graph.claims[0].range = None;
        graph.claims[0].basis = Basis::Observed;
        assert!(graph.validate().unwrap_err().contains("no source"));
    }

    #[test]
    fn evidence_references_must_resolve_to_a_well_formed_source() {
        let source = Source { id: "drawing".into(), sha256: "a".repeat(64), description: "Nailer drawing".into() };
        let observed = Claim {
            evidence: vec![EvidenceRef { source: "drawing".into(), locator: "page 1, outline A".into() }],
            basis: Basis::Observed,
            ..claim("outline", &[])
        };
        let mut graph = EvidenceGraph { sources: vec![source], claims: vec![observed] };
        assert!(graph.validate().is_ok());
        graph.claims[0].evidence[0].source = "missing".into();
        assert!(graph.validate().unwrap_err().contains("invalid evidence"));
        graph.claims[0].evidence[0].source = "drawing".into();
        graph.sources[0].sha256 = "not-a-sha256".into();
        assert!(graph.validate().unwrap_err().contains("invalid source"));
    }

    #[test]
    fn source_bytes_must_match_the_recorded_sha256() {
        let graph = EvidenceGraph {
            sources: vec![Source {
                id: "fixture".into(),
                sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
                description: "Known SHA-256 fixture".into(),
            }],
            claims: vec![],
        };
        assert!(graph.verify_source_bytes("fixture", b"abc").is_ok());
        assert!(graph.verify_source_bytes("fixture", b"abd").unwrap_err().contains("mismatch"));
        assert!(graph.verify_source_bytes("missing", b"abc").unwrap_err().contains("unknown source"));
    }

    #[test]
    fn observed_ranges_need_units_and_ranges_are_finite() {
        let mut observed = Claim {
            basis: Basis::Observed,
            range: Some([2.0, 2.0]),
            unit: Some("mm".into()),
            evidence: vec![EvidenceRef { source: "drawing".into(), locator: "dimension 4".into() }],
            ..claim("diameter", &[])
        };
        let mut graph = EvidenceGraph {
            sources: vec![Source { id: "drawing".into(), sha256: "b".repeat(64), description: "Dimensioned drawing".into() }],
            claims: vec![observed.clone()],
        };
        assert!(graph.validate().is_ok());
        observed.unit = None;
        graph.claims[0] = observed.clone();
        assert!(graph.validate().unwrap_err().contains("range or unit"));
        observed.unit = Some("mm".into());
        observed.range = Some([f64::NAN, 2.0]);
        graph.claims[0] = observed;
        assert!(graph.validate().unwrap_err().contains("range or unit"));
    }

    #[test]
    fn strict_deserialization_rejects_unknown_fields() {
        let value = serde_json::json!({"sources":[],"claims":[],"bim":true});
        assert!(serde_json::from_value::<EvidenceGraph>(value).is_err());
        let value = serde_json::json!({"id":"s","sha256":"a","description":"d","extra":true});
        assert!(serde_json::from_value::<Source>(value).is_err());
    }

    #[test]
    fn base64_decodes_binary_pdf_bytes_and_enforces_format_and_limits() {
        let payload = SourcePayload { encoding: SourceEncoding::Base64, data: "JVBERi0xLjcKJeLjz9MKc3RyZWFtAP8=".into() };
        let bytes = payload.decode().unwrap();
        assert_eq!(bytes, b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\nstream\x00\xff");
        assert!(SourcePayload { encoding: SourceEncoding::Base64, data: "ab=c".into() }.decode().is_err());
        assert!(SourcePayload { encoding: SourceEncoding::Base64, data: "YR==".into() }.decode().is_err());
        assert!(SourcePayload { encoding: SourceEncoding::Utf8, data: "x".repeat(MAX_SOURCE_BYTES + 1) }.decode().is_err());
        assert!(SourcePayload { encoding: SourceEncoding::Base64, data: "A".repeat(MAX_SOURCE_BYTES.div_ceil(3) * 4 + 4) }.decode().is_err());
    }

    #[test]
    fn payload_map_verifies_pdf_like_fixture_and_total_cap() {
        let graph = EvidenceGraph {
            sources: vec![Source {
                id: "pdf".into(),
                sha256: "c49dc57b25538f0abbcdd6494b56a5a1a7bac0de12eeea4e5ae61ff74838b9b4".into(),
                description: "PDF byte fixture".into(),
            }],
            claims: vec![],
        };
        let payloads =
            BTreeMap::from([("pdf".into(), SourcePayload { encoding: SourceEncoding::Base64, data: "JVBERi0xLjcKJeLjz9MKc3RyZWFtAP8=".into() })]);
        assert_eq!(graph.verify_source_payloads(&payloads).unwrap(), 23);
        let bad = BTreeMap::from([("pdf".into(), SourcePayload { encoding: SourceEncoding::Base64, data: "YWJj".into() })]);
        assert!(graph.verify_source_payloads(&bad).unwrap_err().contains("mismatch"));
        let unknown = BTreeMap::from([("other".into(), SourcePayload { encoding: SourceEncoding::Utf8, data: String::new() })]);
        assert!(graph.verify_source_payloads(&unknown).is_err());
    }

    #[test]
    fn source_payloads_obey_total_decoded_byte_cap() {
        use sha2::Digest as _;
        let data = "x".repeat(MAX_SOURCE_BYTES);
        let digest = format!("{:x}", sha2::Sha256::digest(data.as_bytes()));
        let sources =
            ["a", "b", "c"].into_iter().map(|id| Source { id: id.into(), sha256: digest.clone(), description: "bounded fixture".into() }).collect();
        let graph = EvidenceGraph { sources, claims: vec![] };
        let payload = SourcePayload { encoding: SourceEncoding::Utf8, data };
        let payloads = ["a", "b", "c"].into_iter().map(|id| (id.into(), payload.clone())).collect();
        assert!(graph.verify_source_payloads(&payloads).unwrap_err().contains("total byte limit"));
    }
}
