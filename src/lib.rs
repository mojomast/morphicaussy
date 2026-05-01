use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DecisionCase {
    pub title: String,
    pub open_question: String,
    #[serde(default)]
    pub context: String,
    #[serde(default)]
    pub deadline: String,
    #[serde(default)]
    pub current_binary_frame: String,
    #[serde(default)]
    pub emotional_temperature: u8,
    pub parameters: Vec<MorphParameter>,
    #[serde(default)]
    pub rules: Vec<ConsistencyRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MorphParameter {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_required")]
    pub required: bool,
    pub values: Vec<ParameterValue>,
}

fn default_required() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ParameterValue {
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_weight")]
    pub feasibility: u8,
    #[serde(default = "default_weight")]
    pub desirability: u8,
    #[serde(default = "default_weight")]
    pub reversibility: u8,
    #[serde(default = "default_weight")]
    pub cost: u8,
    #[serde(default)]
    pub evidence_hint: String,
}

fn default_weight() -> u8 {
    5
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum RuleRelation {
    Incompatible,
    Tension,
    MustPair,
}

impl Default for RuleRelation {
    fn default() -> Self {
        RuleRelation::Incompatible
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConsistencyRule {
    pub value_a: String,
    pub value_b: String,
    #[serde(default)]
    pub relation: RuleRelation,
    #[serde(default = "default_severity")]
    pub severity: u8,
    pub rationale: String,
}

fn default_severity() -> u8 {
    10
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConfigurationPath {
    pub id: usize,
    pub selections: BTreeMap<String, String>,
    pub status: PathStatus,
    pub feasibility_score: f32,
    pub desirability_score: f32,
    pub reversibility_score: f32,
    pub cost_score: f32,
    pub cluster_label: String,
    pub conflicts: Vec<String>,
    pub tensions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum PathStatus {
    Viable,
    Tension,
    Impossible,
    Dominated,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnalysisReport {
    pub title: String,
    pub raw_combination_count: usize,
    pub viable_count: usize,
    pub tension_count: usize,
    pub impossible_count: usize,
    pub dominated_count: usize,
    pub overbreadth_warnings: Vec<String>,
    pub paths: Vec<ConfigurationPath>,
    pub sensitivity: Vec<SensitivityDriver>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SensitivityDriver {
    pub parameter: String,
    pub viable_range: usize,
    pub note: String,
}

impl DecisionCase {
    pub fn validate(&self) -> Result<(), String> {
        if self.title.trim().is_empty() {
            return Err("decision title is required".into());
        }
        if self.parameters.is_empty() {
            return Err("at least one parameter is required".into());
        }
        let mut labels = BTreeSet::new();
        for p in &self.parameters {
            if p.name.trim().is_empty() {
                return Err("parameter name is required".into());
            }
            if p.values.is_empty() {
                return Err(format!("parameter '{}' needs values", p.name));
            }
            for v in &p.values {
                if v.label.trim().is_empty() {
                    return Err(format!("parameter '{}' has blank value", p.name));
                }
                if !labels.insert(v.label.clone()) {
                    return Err(format!("duplicate value label '{}'", v.label));
                }
            }
        }
        for r in &self.rules {
            if r.rationale.trim().is_empty() {
                return Err("every consistency rule needs a rationale".into());
            }
            if !labels.contains(&r.value_a) || !labels.contains(&r.value_b) {
                return Err(format!(
                    "rule references unknown values '{}' / '{}'",
                    r.value_a, r.value_b
                ));
            }
        }
        Ok(())
    }

    pub fn raw_combination_count(&self) -> usize {
        self.parameters
            .iter()
            .map(|p| p.values.len().max(1))
            .product()
    }

    pub fn analyze(&self) -> Result<AnalysisReport, String> {
        self.validate()?;
        let raw = self.raw_combination_count();
        let mut paths = Vec::new();
        let mut selections = BTreeMap::new();
        self.build_paths(0, &mut selections, &mut paths);
        for (idx, path) in paths.iter_mut().enumerate() {
            path.id = idx + 1;
            self.apply_rules(path);
            self.score_path(path);
            path.cluster_label = Self::cluster_for(path);
        }
        mark_dominated(&mut paths);
        let sensitivity = self.compute_sensitivity();
        let overbreadth_warnings = self.overbreadth_warnings(raw);
        Ok(AnalysisReport {
            title: self.title.clone(),
            raw_combination_count: raw,
            viable_count: paths
                .iter()
                .filter(|p| p.status == PathStatus::Viable)
                .count(),
            tension_count: paths
                .iter()
                .filter(|p| p.status == PathStatus::Tension)
                .count(),
            impossible_count: paths
                .iter()
                .filter(|p| p.status == PathStatus::Impossible)
                .count(),
            dominated_count: paths
                .iter()
                .filter(|p| p.status == PathStatus::Dominated)
                .count(),
            paths,
            sensitivity,
            overbreadth_warnings,
        })
    }

    fn build_paths(
        &self,
        idx: usize,
        selections: &mut BTreeMap<String, String>,
        out: &mut Vec<ConfigurationPath>,
    ) {
        if idx == self.parameters.len() {
            out.push(ConfigurationPath {
                id: 0,
                selections: selections.clone(),
                status: PathStatus::Viable,
                feasibility_score: 0.0,
                desirability_score: 0.0,
                reversibility_score: 0.0,
                cost_score: 0.0,
                cluster_label: String::new(),
                conflicts: Vec::new(),
                tensions: Vec::new(),
            });
            return;
        }
        let param = &self.parameters[idx];
        for value in &param.values {
            selections.insert(param.name.clone(), value.label.clone());
            self.build_paths(idx + 1, selections, out);
        }
        selections.remove(&param.name);
    }

    fn apply_rules(&self, path: &mut ConfigurationPath) {
        let selected: BTreeSet<&String> = path.selections.values().collect();
        let mut must_pair_missing = false;
        for rule in &self.rules {
            let has_a = selected.contains(&rule.value_a);
            let has_b = selected.contains(&rule.value_b);
            match rule.relation {
                RuleRelation::Incompatible if has_a && has_b => {
                    path.conflicts.push(rule.rationale.clone());
                }
                RuleRelation::Tension if has_a && has_b => {
                    path.tensions.push(rule.rationale.clone());
                }
                RuleRelation::MustPair if has_a && !has_b || has_b && !has_a => {
                    must_pair_missing = true;
                    path.conflicts.push(rule.rationale.clone());
                }
                _ => {}
            }
        }
        if !path.conflicts.is_empty() || must_pair_missing {
            path.status = PathStatus::Impossible;
        } else if !path.tensions.is_empty() {
            path.status = PathStatus::Tension;
        }
    }

    fn score_path(&self, path: &mut ConfigurationPath) {
        let mut n = 0.0;
        let mut feasibility = 0.0;
        let mut desirability = 0.0;
        let mut reversibility = 0.0;
        let mut cost = 0.0;
        for param in &self.parameters {
            if let Some(label) = path.selections.get(&param.name) {
                if let Some(value) = param.values.iter().find(|v| &v.label == label) {
                    n += 1.0;
                    feasibility += value.feasibility as f32;
                    desirability += value.desirability as f32;
                    reversibility += value.reversibility as f32;
                    cost += value.cost as f32;
                }
            }
        }
        let denom = if n == 0.0 { 1.0 } else { n };
        path.feasibility_score = feasibility / denom;
        path.desirability_score = desirability / denom;
        path.reversibility_score = reversibility / denom;
        path.cost_score = cost / denom;
        if path.status == PathStatus::Tension {
            path.feasibility_score = (path.feasibility_score - 1.0).max(0.0);
        }
        if path.status == PathStatus::Impossible {
            path.feasibility_score = 0.0;
        }
    }

    fn cluster_for(path: &ConfigurationPath) -> String {
        let mut strongest = None;
        let mut score = f32::MIN;
        for (param, value) in &path.selections {
            let local = if param.to_lowercase().contains("risk")
                || param.to_lowercase().contains("revers")
            {
                2.0
            } else {
                1.0
            };
            if local > score {
                score = local;
                strongest = Some((param, value));
            }
        }
        strongest
            .map(|(p, v)| format!("{}: {} island", p, v))
            .unwrap_or_else(|| "unclustered island".into())
    }

    fn compute_sensitivity(&self) -> Vec<SensitivityDriver> {
        let mut drivers = Vec::new();
        for param in &self.parameters {
            let mut counts = Vec::new();
            for value in &param.values {
                let mut clone = self.clone();
                if let Some(p) = clone.parameters.iter_mut().find(|p| p.name == param.name) {
                    p.values = vec![value.clone()];
                }
                let count = clone
                    .analyze_without_sensitivity()
                    .map(|r| r.viable_count + r.tension_count)
                    .unwrap_or(0);
                counts.push(count);
            }
            let min = counts.iter().min().copied().unwrap_or(0);
            let max = counts.iter().max().copied().unwrap_or(0);
            drivers.push(SensitivityDriver {
                parameter: param.name.clone(),
                viable_range: max.saturating_sub(min),
                note: format!(
                    "Changing this dimension shifts plausible paths from {} to {}.",
                    min, max
                ),
            });
        }
        drivers.sort_by(|a, b| {
            b.viable_range
                .cmp(&a.viable_range)
                .then(a.parameter.cmp(&b.parameter))
        });
        drivers
    }

    fn analyze_without_sensitivity(&self) -> Result<AnalysisReport, String> {
        self.validate()?;
        let raw = self.raw_combination_count();
        let mut paths = Vec::new();
        let mut selections = BTreeMap::new();
        self.build_paths(0, &mut selections, &mut paths);
        for (idx, path) in paths.iter_mut().enumerate() {
            path.id = idx + 1;
            self.apply_rules(path);
            self.score_path(path);
            path.cluster_label = Self::cluster_for(path);
        }
        mark_dominated(&mut paths);
        Ok(AnalysisReport {
            title: self.title.clone(),
            raw_combination_count: raw,
            viable_count: paths
                .iter()
                .filter(|p| p.status == PathStatus::Viable)
                .count(),
            tension_count: paths
                .iter()
                .filter(|p| p.status == PathStatus::Tension)
                .count(),
            impossible_count: paths
                .iter()
                .filter(|p| p.status == PathStatus::Impossible)
                .count(),
            dominated_count: paths
                .iter()
                .filter(|p| p.status == PathStatus::Dominated)
                .count(),
            overbreadth_warnings: self.overbreadth_warnings(raw),
            paths,
            sensitivity: Vec::new(),
        })
    }

    fn overbreadth_warnings(&self, raw: usize) -> Vec<String> {
        let mut warnings = Vec::new();
        if raw > 250 {
            warnings.push(format!(
                "{} raw paths is too many for reflection; split or merge dimensions.",
                raw
            ));
        }
        for p in &self.parameters {
            if p.values.len() > 6 {
                warnings.push(format!(
                    "'{}' has {} values; make the range sharper.",
                    p.name,
                    p.values.len()
                ));
            }
            if p.values.len() < 2 {
                warnings.push(format!(
                    "'{}' has only one value; it may be an assumption, not a dimension.",
                    p.name
                ));
            }
        }
        warnings
    }
}

fn mark_dominated(paths: &mut [ConfigurationPath]) {
    let snapshot = paths.to_vec();
    for path in paths.iter_mut() {
        if path.status == PathStatus::Impossible {
            continue;
        }
        let dominated = snapshot.iter().any(|other| {
            other.id != path.id
                && other.status != PathStatus::Impossible
                && other.feasibility_score >= path.feasibility_score
                && other.desirability_score >= path.desirability_score
                && other.reversibility_score >= path.reversibility_score
                && other.cost_score <= path.cost_score
                && (other.feasibility_score > path.feasibility_score
                    || other.desirability_score > path.desirability_score
                    || other.reversibility_score > path.reversibility_score
                    || other.cost_score < path.cost_score)
        });
        if dominated {
            path.status = PathStatus::Dominated;
        }
    }
}

pub fn sample_case() -> DecisionCase {
    DecisionCase {
        title: "Overloaded evenings".into(),
        open_question: "How should I redesign weeknight commitments without losing momentum?"
            .into(),
        context: "Too many obligations, low energy, and several possible hybrid plans.".into(),
        deadline: "review in 8 weeks".into(),
        current_binary_frame: "quit everything vs push through".into(),
        emotional_temperature: 7,
        parameters: vec![
            MorphParameter {
                name: "Time budget".into(),
                description: "Weekly commitment size".into(),
                required: true,
                values: vec![
                    val("two protected evenings", 8, 7, 8, 3),
                    val("one public sprint", 6, 8, 5, 5),
                    val("full pause", 9, 4, 9, 1),
                ],
            },
            MorphParameter {
                name: "Support model".into(),
                description: "How help enters the plan".into(),
                required: true,
                values: vec![
                    val("solo reset", 7, 6, 8, 2),
                    val("accountability partner", 8, 8, 6, 4),
                    val("paid help", 6, 9, 6, 8),
                ],
            },
            MorphParameter {
                name: "Risk posture".into(),
                description: "How reversible the plan must be".into(),
                required: true,
                values: vec![
                    val("reversible 8-week trial", 9, 8, 10, 3),
                    val("irreversible commitment", 4, 9, 2, 7),
                ],
            },
            MorphParameter {
                name: "Scope".into(),
                description: "What gets changed".into(),
                required: true,
                values: vec![
                    val("minimum viable routine", 9, 7, 9, 2),
                    val("whole-life redesign", 4, 9, 4, 9),
                ],
            },
        ],
        rules: vec![
            ConsistencyRule {
                value_a: "full pause".into(),
                value_b: "one public sprint".into(),
                relation: RuleRelation::Incompatible,
                severity: 10,
                rationale: "A public sprint contradicts a full pause.".into(),
            },
            ConsistencyRule {
                value_a: "paid help".into(),
                value_b: "minimum viable routine".into(),
                relation: RuleRelation::Tension,
                severity: 4,
                rationale: "Paid help may be too heavy for a minimum routine.".into(),
            },
            ConsistencyRule {
                value_a: "irreversible commitment".into(),
                value_b: "whole-life redesign".into(),
                relation: RuleRelation::Incompatible,
                severity: 9,
                rationale: "Big redesigns need a reversible review point.".into(),
            },
        ],
    }
}

fn val(
    label: &str,
    feasibility: u8,
    desirability: u8,
    reversibility: u8,
    cost: u8,
) -> ParameterValue {
    ParameterValue {
        label: label.into(),
        description: String::new(),
        feasibility,
        desirability,
        reversibility,
        cost,
        evidence_hint: String::new(),
    }
}

pub fn render_dashboard(report: &AnalysisReport, limit: usize) -> String {
    let mut out = String::new();
    out.push_str(&format!("Morphica decision field: {}\n", report.title));
    out.push_str(&format!(
        "Raw paths: {} | Viable: {} | Tension: {} | Impossible: {} | Dominated: {}\n",
        report.raw_combination_count,
        report.viable_count,
        report.tension_count,
        report.impossible_count,
        report.dominated_count
    ));
    if !report.overbreadth_warnings.is_empty() {
        out.push_str("\nFrame warnings:\n");
        for w in &report.overbreadth_warnings {
            out.push_str(&format!("  - {}\n", w));
        }
    }
    out.push_str("\nTop plausible paths:\n");
    let mut paths: Vec<_> = report
        .paths
        .iter()
        .filter(|p| p.status != PathStatus::Impossible && p.status != PathStatus::Dominated)
        .collect();
    paths.sort_by(|a, b| {
        score(b)
            .partial_cmp(&score(a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for path in paths.into_iter().take(limit) {
        out.push_str(&format!(
            "  #{} {:?} {:.1}/10 — {}\n",
            path.id,
            path.status,
            score(path),
            path.cluster_label
        ));
        for (param, value) in &path.selections {
            out.push_str(&format!("     {} = {}\n", param, value));
        }
        if !path.tensions.is_empty() {
            out.push_str(&format!("     tensions: {}\n", path.tensions.join("; ")));
        }
    }
    out.push_str("\nSensitivity drivers:\n");
    for s in report.sensitivity.iter().take(3) {
        out.push_str(&format!("  - {}: {}\n", s.parameter, s.note));
    }
    out
}

pub fn render_receipt(
    case: &DecisionCase,
    report: &AnalysisReport,
    path_id: usize,
) -> Result<String, String> {
    let path = report
        .paths
        .iter()
        .find(|p| p.id == path_id)
        .ok_or_else(|| format!("unknown path id {}", path_id))?;
    let mut out = String::new();
    out.push_str(&format!("# Option-space receipt: {}\n\n", case.title));
    out.push_str(&format!("Question: {}\n\n", case.open_question));
    out.push_str("Chosen configuration:\n");
    for (param, value) in &path.selections {
        out.push_str(&format!("- **{}**: {}\n", param, value));
    }
    out.push_str(&format!("\nStatus: {:?}\nFeasibility: {:.1}/10\nDesirability: {:.1}/10\nReversibility: {:.1}/10\nCost load: {:.1}/10\n", path.status, path.feasibility_score, path.desirability_score, path.reversibility_score, path.cost_score));
    out.push_str("\nFirst test: run the smallest reversible experiment that preserves this configuration for one week, then update one parameter value from evidence.\n");
    out.push_str(&format!(
        "\nDiscarded hard-impossible paths: {}. Dominated paths retained in memory: {}.\n",
        report.impossible_count, report.dominated_count
    ));
    Ok(out)
}

pub fn score(path: &ConfigurationPath) -> f32 {
    (path.feasibility_score * 0.4)
        + (path.desirability_score * 0.3)
        + (path.reversibility_score * 0.2)
        + ((10.0 - path.cost_score) * 0.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_has_expected_raw_space() {
        assert_eq!(sample_case().raw_combination_count(), 36);
    }

    #[test]
    fn validation_rejects_blank_title() {
        let mut c = sample_case();
        c.title = "".into();
        assert!(c.validate().is_err());
    }

    #[test]
    fn validation_rejects_duplicate_value_labels() {
        let mut c = sample_case();
        c.parameters[1].values[0].label = c.parameters[0].values[0].label.clone();
        assert!(c.validate().is_err());
    }

    #[test]
    fn hard_incompatibility_prunes_paths() {
        let r = sample_case().analyze().unwrap();
        assert!(r.impossible_count > 0);
        assert!(r.viable_count > 0);
    }

    #[test]
    fn tensions_remain_plausible_but_flagged() {
        let r = sample_case().analyze().unwrap();
        assert!(r.tension_count > 0);
        assert!(r.paths.iter().any(|p| p.status == PathStatus::Tension));
    }

    #[test]
    fn dominated_paths_are_marked() {
        let r = sample_case().analyze().unwrap();
        assert!(r.dominated_count > 0);
    }

    #[test]
    fn sensitivity_is_sorted() {
        let r = sample_case().analyze().unwrap();
        assert!(!r.sensitivity.is_empty());
        for pair in r.sensitivity.windows(2) {
            assert!(pair[0].viable_range >= pair[1].viable_range);
        }
    }

    #[test]
    fn dashboard_mentions_option_space() {
        let c = sample_case();
        let r = c.analyze().unwrap();
        let d = render_dashboard(&r, 3);
        assert!(d.contains("Raw paths"));
        assert!(d.contains("Top plausible paths"));
    }

    #[test]
    fn receipt_contains_selected_values() {
        let c = sample_case();
        let r = c.analyze().unwrap();
        let path = r
            .paths
            .iter()
            .find(|p| p.status == PathStatus::Viable)
            .unwrap();
        let receipt = render_receipt(&c, &r, path.id).unwrap();
        assert!(receipt.contains("Option-space receipt"));
        assert!(receipt.contains("Chosen configuration"));
    }

    #[test]
    fn unknown_receipt_path_errors() {
        let c = sample_case();
        let r = c.analyze().unwrap();
        assert!(render_receipt(&c, &r, 999).is_err());
    }

    #[test]
    fn json_roundtrip_preserves_case() {
        let c = sample_case();
        let text = serde_json::to_string(&c).unwrap();
        let decoded: DecisionCase = serde_json::from_str(&text).unwrap();
        assert_eq!(decoded.title, c.title);
    }

    #[test]
    fn overbroad_field_warns() {
        let mut c = sample_case();
        c.parameters.push(MorphParameter {
            name: "Extra".into(),
            description: String::new(),
            required: true,
            values: vec![
                val("a", 5, 5, 5, 5),
                val("b", 5, 5, 5, 5),
                val("c", 5, 5, 5, 5),
                val("d", 5, 5, 5, 5),
                val("e", 5, 5, 5, 5),
                val("f", 5, 5, 5, 5),
                val("g", 5, 5, 5, 5),
            ],
        });
        let r = c.analyze().unwrap();
        assert!(!r.overbreadth_warnings.is_empty());
    }
}
