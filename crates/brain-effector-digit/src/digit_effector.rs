use brain_constants::PhysicsConstants;
use brain_effector::{DynamicSignature, Effector, EffectorEmit, SignatureBuilder, TickEffector};
use brain_entity::plasticity::FireEvent;
use std::collections::VecDeque;

#[derive(Debug, Clone)]
pub struct DigitEffectorConfig {
    pub min_template_count: u64,
    pub min_ready_digits: usize,
    pub confidence_floor: f32,
    pub adaptive_confidence: bool,
    pub adaptive_quantile: f32,
    pub adaptive_window: usize,
    pub warmup_windows: u64,
    pub dual_channel_templates: bool,
    pub blend_clean_weight: f32,
    pub blend_perturbed_weight: f32,
    pub bootstrap_cross_channel_training: bool,
    pub train_on_perturbed: bool,
    pub score_on_perturbed: bool,
}

impl Default for DigitEffectorConfig {
    fn default() -> Self {
        Self {
            min_template_count: 2,
            min_ready_digits: 10,
            confidence_floor: 0.08,
            adaptive_confidence: true,
            adaptive_quantile: 0.35,
            adaptive_window: 120,
            warmup_windows: 100,
            dual_channel_templates: true,
            blend_clean_weight: 0.75,
            blend_perturbed_weight: 0.75,
            bootstrap_cross_channel_training: true,
            train_on_perturbed: true,
            score_on_perturbed: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DigitOutput {
    pub predicted_digit: Option<u8>,
    pub confidence: f32,
    pub distances: [f64; 10],
    pub ground_truth_digit: Option<u8>,
}

#[derive(Debug, Clone)]
struct Template {
    mean: Vec<f64>,
    m2: Vec<f64>, // Welford 在线方差: sum of (x - mean)^2
    count: u64,
}

#[derive(Debug, Clone)]
struct DigitTemplateEffector {
    templates: [Option<Template>; 10],
}

impl DigitTemplateEffector {
    fn new() -> Self {
        Self {
            templates: std::array::from_fn(|_| None),
        }
    }

    fn update_template(&mut self, digit: u8, features: &[f64]) {
        let idx = digit as usize;
        match &mut self.templates[idx] {
            Some(t) => {
                t.count += 1;
                let n = t.count as f64;
                for i in 0..t.mean.len() {
                    let delta = features[i] - t.mean[i];
                    t.mean[i] += delta / n;
                    let delta2 = features[i] - t.mean[i];
                    t.m2[i] += delta * delta2;
                }
            }
            None => {
                self.templates[idx] = Some(Template {
                    mean: features.to_vec(),
                    m2: vec![0.0; features.len()],
                    count: 1,
                });
            }
        }
    }

    fn parse_digit(note: Option<&str>) -> Option<u8> {
        let note = note?;
        let prefix = "数字:";
        let start = note.find(prefix)? + prefix.len();
        let ch = note[start..].chars().next()?;
        ch.to_digit(10).map(|d| d as u8)
    }

    fn is_perturbed(note: Option<&str>) -> bool {
        note.map(|n| n.contains("扰动")).unwrap_or(false)
    }

    fn euclidean_distance(a: &[f64], b: &[f64]) -> f64 {
        if a.len() != b.len() || a.is_empty() {
            return f64::INFINITY;
        }
        let sum_sq: f64 = a
            .iter()
            .zip(b.iter())
            .map(|(&x, &y)| (x - y) * (x - y))
            .sum();
        sum_sq.sqrt()
    }

    /// 余弦距离 = 1 - cosine_similarity。范围 [0, 2]。
    /// 对高维稀疏向量更鲁棒——不受零维度影响。
    fn cosine_distance(a: &[f64], b: &[f64]) -> f64 {
        if a.len() != b.len() || a.is_empty() {
            return f64::INFINITY;
        }
        let mut dot = 0.0_f64;
        let mut norm_a = 0.0_f64;
        let mut norm_b = 0.0_f64;
        for (&x, &y) in a.iter().zip(b.iter()) {
            dot += x * y;
            norm_a += x * x;
            norm_b += y * y;
        }
        let denom = norm_a.sqrt() * norm_b.sqrt();
        if denom < 1e-15 {
            return 1.0; // 零向量→中等距离
        }
        1.0 - (dot / denom).clamp(-1.0, 1.0)
    }

    /// 计算每个特征维度的 Fisher 判别权重：between-class variance / within-class variance
    fn compute_dimension_weights(&self, ndim: usize) -> Vec<f64> {
        let mut templates_data: Vec<(&Vec<f64>, &Vec<f64>, u64)> = Vec::new();
        for tpl_opt in &self.templates {
            if let Some(tpl) = tpl_opt {
                if tpl.mean.len() == ndim && tpl.count >= 2 {
                    templates_data.push((&tpl.mean, &tpl.m2, tpl.count));
                }
            }
        }
        if templates_data.len() < 2 {
            return vec![1.0; ndim];
        }
        let n = templates_data.len() as f64;
        let mut weights = Vec::with_capacity(ndim);
        for j in 0..ndim {
            // Between-class variance: var of template means
            let grand_mean: f64 = templates_data.iter().map(|(m, _, _)| m[j]).sum::<f64>() / n;
            let between_var: f64 = templates_data
                .iter()
                .map(|(m, _, _)| (m[j] - grand_mean).powi(2))
                .sum::<f64>()
                / n;

            // Within-class variance: average of per-class variances
            let within_var: f64 = templates_data
                .iter()
                .map(|(_, m2, count)| m2[j] / (*count as f64).max(1.0))
                .sum::<f64>()
                / n;

            // Fisher ratio: between / (within + ε)
            weights.push(between_var / (within_var + 1e-12));
        }
        // 归一化权重使均值=1
        let mean_w: f64 = weights.iter().sum::<f64>() / ndim as f64;
        if mean_w > 1e-15 {
            for w in &mut weights {
                *w /= mean_w;
            }
        }
        weights
    }

    /// 加权欧几里得距离
    fn weighted_euclidean(a: &[f64], b: &[f64], weights: &[f64]) -> f64 {
        if a.len() != b.len() || a.is_empty() {
            return f64::INFINITY;
        }
        let sum_sq: f64 = a
            .iter()
            .zip(b.iter())
            .zip(weights.iter())
            .map(|((&x, &y), &w)| w * (x - y) * (x - y))
            .sum();
        sum_sq.sqrt()
    }

    /// 计算每个模板的隔离度：到其他模板的平均加权距离。
    /// 高隔离度 = 模板远离其他模板（如 d1）。低隔离度 = 模板在"中心"附近（如 d5）。
    fn compute_template_isolation(&self, ndim: usize, weights: &[f64]) -> [f64; 10] {
        let mut isolation = [1.0_f64; 10];
        let mut valid: Vec<usize> = Vec::new();
        for i in 0..10 {
            if let Some(tpl) = &self.templates[i] {
                if tpl.mean.len() == ndim && tpl.count >= 2 {
                    valid.push(i);
                }
            }
        }
        if valid.len() < 2 {
            return isolation;
        }
        for &i in &valid {
            let mut sum_d = 0.0;
            let mut cnt = 0;
            for &j in &valid {
                if i == j {
                    continue;
                }
                let d = Self::weighted_euclidean(
                    &self.templates[i].as_ref().unwrap().mean,
                    &self.templates[j].as_ref().unwrap().mean,
                    weights,
                );
                sum_d += d;
                cnt += 1;
            }
            if cnt > 0 {
                isolation[i] = sum_d / cnt as f64;
            }
        }
        isolation
    }

    fn templates_ready(&self, min_template_count: u64) -> usize {
        self.templates
            .iter()
            .flatten()
            .filter(|t| t.count >= min_template_count)
            .count()
    }

    fn template_count(&self, digit: usize) -> u64 {
        self.templates[digit].as_ref().map(|t| t.count).unwrap_or(0)
    }

    fn predict(&self, signature: &DynamicSignature) -> (Option<u8>, f32, [f64; 10]) {
        let ndim = signature.features.len();
        let weights = self.compute_dimension_weights(ndim);

        let mut distances = [f64::INFINITY; 10];
        let mut best: Option<(usize, f64)> = None;
        let mut second = f64::INFINITY;

        for i in 0..10 {
            let Some(tpl) = &self.templates[i] else {
                continue;
            };
            if tpl.mean.len() != ndim {
                continue;
            }
            let d = Self::weighted_euclidean(&signature.features, &tpl.mean, &weights);
            distances[i] = d;
            match best {
                None => best = Some((i, d)),
                Some((_, bd)) if d < bd => {
                    second = bd;
                    best = Some((i, d));
                }
                _ if d < second => second = d,
                _ => {}
            }
        }

        let (predicted_digit, confidence) = match best {
            Some((idx, best_d)) if best_d.is_finite() => {
                let conf = if second.is_finite() {
                    (1.0 - (best_d / (second + 1e-9))).clamp(0.0, 1.0) as f32
                } else {
                    1.0
                };
                (Some(idx as u8), conf)
            }
            _ => (None, 0.0),
        };

        (predicted_digit, confidence, distances)
    }
}

impl Effector for DigitTemplateEffector {
    type Output = DigitOutput;

    fn readback(
        &mut self,
        signature: &DynamicSignature,
        observe_note: Option<&str>,
    ) -> Self::Output {
        let gt = Self::parse_digit(observe_note);
        let (predicted_digit, confidence, distances) = self.predict(signature);

        DigitOutput {
            predicted_digit,
            confidence,
            distances,
            ground_truth_digit: gt,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DigitEffectorStats {
    pub total_windows: u64,
    pub total_ground_truth: u64,
    pub decided: u64,
    pub abstained: u64,
    pub warmup_remaining: u64,
    pub total_scored: u64,
    pub correct: u64,
    pub accuracy_on_decided: f64,
    pub overall_accuracy: f64,
    pub coverage: f64,
    pub effective_confidence_floor: f32,
    pub templates_ready: usize,
    pub templates_ready_clean: usize,
    pub templates_ready_perturbed: usize,
    pub template_counts: [u64; 10],
    pub template_counts_clean: [u64; 10],
    pub template_counts_perturbed: [u64; 10],
    pub per_digit_total: [u64; 10],
    pub per_digit_correct: [u64; 10],
    pub confusion: [[u64; 10]; 10],
}

#[derive(Debug, Clone)]
pub struct DigitCyclingEffector {
    cfg: DigitEffectorConfig,
    builder: SignatureBuilder,
    readout_clean: DigitTemplateEffector,
    readout_perturbed: DigitTemplateEffector,
    total_windows: u64,
    total_ground_truth: u64,
    decided: u64,
    abstained: u64,
    confusion: [[u64; 10]; 10],
    total_scored: u64,
    correct: u64,
    per_digit_total: [u64; 10],
    per_digit_correct: [u64; 10],
    recent_confidences: VecDeque<f32>,
    effective_confidence_floor: f32,
    last_output: Option<DigitOutput>,
}

impl DigitCyclingEffector {
    pub fn new(constants: &PhysicsConstants, window_ticks: u64, spatial_bins: usize) -> Self {
        Self::new_with_config(
            constants,
            window_ticks,
            spatial_bins,
            DigitEffectorConfig::default(),
        )
    }

    pub fn new_with_config(
        constants: &PhysicsConstants,
        window_ticks: u64,
        spatial_bins: usize,
        cfg: DigitEffectorConfig,
    ) -> Self {
        let init_floor = cfg.confidence_floor;
        Self {
            cfg,
            builder: SignatureBuilder::new(
                window_ticks,
                spatial_bins,
                constants.n_transmitter_types,
                constants.space_radius,
            ),
            readout_clean: DigitTemplateEffector::new(),
            readout_perturbed: DigitTemplateEffector::new(),
            total_windows: 0,
            total_ground_truth: 0,
            decided: 0,
            abstained: 0,
            confusion: [[0; 10]; 10],
            total_scored: 0,
            correct: 0,
            per_digit_total: [0; 10],
            per_digit_correct: [0; 10],
            recent_confidences: VecDeque::new(),
            effective_confidence_floor: init_floor,
            last_output: None,
        }
    }

    fn update_adaptive_floor(&mut self, candidate_confidence: f32) {
        if !self.cfg.adaptive_confidence {
            self.effective_confidence_floor = self.cfg.confidence_floor;
            return;
        }

        let window = self.cfg.adaptive_window.max(8);
        self.recent_confidences
            .push_back(candidate_confidence.clamp(0.0, 1.0));
        while self.recent_confidences.len() > window {
            self.recent_confidences.pop_front();
        }

        if self.recent_confidences.len() < 12 {
            self.effective_confidence_floor = self.cfg.confidence_floor;
            return;
        }

        let mut sorted = self.recent_confidences.iter().copied().collect::<Vec<_>>();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

        let q = self.cfg.adaptive_quantile.clamp(0.05, 0.95);
        let idx = ((sorted.len() - 1) as f32 * q) as usize;
        let qv = sorted[idx];
        self.effective_confidence_floor = qv.max(self.cfg.confidence_floor);
    }

    fn templates_fully_ready(&self) -> bool {
        if self.cfg.dual_channel_templates {
            self.readout_clean
                .templates_ready(self.cfg.min_template_count)
                >= self.cfg.min_ready_digits
                && self
                    .readout_perturbed
                    .templates_ready(self.cfg.min_template_count)
                    >= self.cfg.min_ready_digits
        } else {
            self.readout_clean
                .templates_ready(self.cfg.min_template_count)
                >= self.cfg.min_ready_digits
        }
    }

    fn fuse_distances(clean: [f64; 10], pert: [f64; 10], w_clean: f32, w_pert: f32) -> [f64; 10] {
        let mut out = [f64::INFINITY; 10];
        for i in 0..10 {
            let cd = clean[i];
            let pd = pert[i];
            let mut num = 0.0f64;
            let mut den = 0.0f64;
            if cd.is_finite() {
                num += cd * w_clean as f64;
                den += w_clean as f64;
            }
            if pd.is_finite() {
                num += pd * w_pert as f64;
                den += w_pert as f64;
            }
            if den > 0.0 {
                out[i] = num / den;
            }
        }
        out
    }

    fn decode_from_distances(distances: [f64; 10]) -> (Option<u8>, f32) {
        let mut best: Option<(usize, f64)> = None;
        let mut second = f64::INFINITY;
        for (i, d) in distances.iter().copied().enumerate() {
            if !d.is_finite() {
                continue;
            }
            match best {
                None => best = Some((i, d)),
                Some((_, bd)) if d < bd => {
                    second = bd;
                    best = Some((i, d));
                }
                _ if d < second => second = d,
                _ => {}
            }
        }
        match best {
            Some((idx, best_d)) => {
                let conf = if second.is_finite() {
                    (1.0 - (best_d / (second + 1e-9))).clamp(0.0, 1.0) as f32
                } else {
                    1.0
                };
                (Some(idx as u8), conf)
            }
            None => (None, 0.0),
        }
    }

    fn channel_readback(&self, signature: &DynamicSignature, is_perturbed: bool) -> DigitOutput {
        let (_, clean_conf, clean_dist) = self.readout_clean.predict(signature);
        if !self.cfg.dual_channel_templates {
            let (predicted_digit, confidence) = Self::decode_from_distances(clean_dist);
            return DigitOutput {
                predicted_digit,
                confidence: confidence.max(clean_conf),
                distances: clean_dist,
                ground_truth_digit: None,
            };
        }

        let (_, pert_conf, pert_dist) = self.readout_perturbed.predict(signature);
        let clean_w = if is_perturbed {
            1.0 - self.cfg.blend_perturbed_weight.clamp(0.0, 1.0)
        } else {
            self.cfg.blend_clean_weight.clamp(0.0, 1.0)
        };
        let pert_w = if is_perturbed {
            self.cfg.blend_perturbed_weight.clamp(0.0, 1.0)
        } else {
            1.0 - self.cfg.blend_clean_weight.clamp(0.0, 1.0)
        };

        let fused = Self::fuse_distances(clean_dist, pert_dist, clean_w, pert_w);
        let (predicted_digit, confidence) = Self::decode_from_distances(fused);
        DigitOutput {
            predicted_digit,
            confidence: confidence.max(clean_conf).max(pert_conf),
            distances: fused,
            ground_truth_digit: None,
        }
    }

    pub fn stats(&self) -> DigitEffectorStats {
        let accuracy_on_decided = if self.total_scored > 0 {
            self.correct as f64 / self.total_scored as f64
        } else {
            0.0
        };
        let overall_accuracy = if self.total_ground_truth > 0 {
            self.correct as f64 / self.total_ground_truth as f64
        } else {
            0.0
        };
        let coverage = if self.total_ground_truth > 0 {
            self.total_scored as f64 / self.total_ground_truth as f64
        } else {
            0.0
        };
        let template_counts_clean = std::array::from_fn(|d| self.readout_clean.template_count(d));
        let template_counts_perturbed =
            std::array::from_fn(|d| self.readout_perturbed.template_count(d));
        let template_counts = if self.cfg.dual_channel_templates {
            std::array::from_fn(|d| template_counts_clean[d].min(template_counts_perturbed[d]))
        } else {
            template_counts_clean
        };
        let templates_ready_clean = self
            .readout_clean
            .templates_ready(self.cfg.min_template_count);
        let templates_ready_perturbed = self
            .readout_perturbed
            .templates_ready(self.cfg.min_template_count);
        let templates_ready = if self.cfg.dual_channel_templates {
            templates_ready_clean.min(templates_ready_perturbed)
        } else {
            templates_ready_clean
        };

        DigitEffectorStats {
            total_windows: self.total_windows,
            total_ground_truth: self.total_ground_truth,
            decided: self.decided,
            abstained: self.abstained,
            warmup_remaining: self.cfg.warmup_windows.saturating_sub(self.total_windows),
            total_scored: self.total_scored,
            correct: self.correct,
            accuracy_on_decided,
            overall_accuracy,
            coverage,
            effective_confidence_floor: self.effective_confidence_floor,
            templates_ready,
            templates_ready_clean,
            templates_ready_perturbed,
            template_counts,
            template_counts_clean,
            template_counts_perturbed,
            per_digit_total: self.per_digit_total,
            per_digit_correct: self.per_digit_correct,
            confusion: self.confusion,
        }
    }

    pub fn last_output(&self) -> Option<&DigitOutput> {
        self.last_output.as_ref()
    }
}

impl TickEffector for DigitCyclingEffector {
    fn extract_for_tick(
        &mut self,
        tick: u64,
        fire_events: &[FireEvent],
        observe_note: Option<&str>,
    ) -> EffectorEmit {
        let Some(sig) = self.builder.feed_tick(tick, fire_events) else {
            return EffectorEmit::default();
        };
        self.total_windows += 1;

        let gt_digit = DigitTemplateEffector::parse_digit(observe_note);
        let is_perturbed = DigitTemplateEffector::is_perturbed(observe_note);
        if gt_digit.is_some() {
            self.total_ground_truth += 1;
        }

        let mut out = self.channel_readback(&sig, is_perturbed);
        out.ground_truth_digit = gt_digit;
        self.update_adaptive_floor(out.confidence);

        let ready = self.templates_fully_ready();
        let in_warmup = self.total_windows <= self.cfg.warmup_windows;
        if in_warmup || !ready || out.confidence < self.effective_confidence_floor {
            out.predicted_digit = None;
        }

        let allow_train = gt_digit.is_some() && (self.cfg.train_on_perturbed || !is_perturbed);
        if allow_train {
            let d = gt_digit.unwrap_or(0);
            if self.cfg.dual_channel_templates {
                if is_perturbed {
                    self.readout_perturbed.update_template(d, &sig.features);
                    if self.cfg.bootstrap_cross_channel_training
                        && self
                            .readout_clean
                            .templates_ready(self.cfg.min_template_count)
                            < self.cfg.min_ready_digits
                    {
                        self.readout_clean.update_template(d, &sig.features);
                    }
                } else {
                    self.readout_clean.update_template(d, &sig.features);
                    if self.cfg.bootstrap_cross_channel_training
                        && self
                            .readout_perturbed
                            .templates_ready(self.cfg.min_template_count)
                            < self.cfg.min_ready_digits
                    {
                        self.readout_perturbed.update_template(d, &sig.features);
                    }
                }
            } else {
                self.readout_clean.update_template(d, &sig.features);
            }
        }

        let allow_score = self.cfg.score_on_perturbed || !is_perturbed;
        if let Some(gt) = out.ground_truth_digit {
            self.per_digit_total[gt as usize] += 1;
            if allow_score {
                match out.predicted_digit {
                    Some(pred) => {
                        self.decided += 1;
                        self.total_scored += 1;
                        self.confusion[gt as usize][pred as usize] += 1;
                        if gt == pred {
                            self.correct += 1;
                            self.per_digit_correct[gt as usize] += 1;
                        }
                    }
                    None => {
                        self.abstained += 1;
                    }
                }
            }
        }

        let note = match out.predicted_digit {
            Some(d) => Some(format!(
                "输出:{} | conf:{:.2} | ready:{}/{} | warmup:{} | fires:{} | win:{}-{}",
                d,
                out.confidence,
                if self.cfg.dual_channel_templates {
                    self.readout_clean
                        .templates_ready(self.cfg.min_template_count)
                        .min(
                            self.readout_perturbed
                                .templates_ready(self.cfg.min_template_count),
                        )
                } else {
                    self.readout_clean
                        .templates_ready(self.cfg.min_template_count)
                },
                self.cfg.min_ready_digits,
                self.cfg.warmup_windows.saturating_sub(self.total_windows),
                sig.total_fires,
                sig.tick_start,
                sig.tick_end
            )),
            None => Some(format!(
                "输出:拒判 | ready:{}/{} | warmup:{} | conf:{:.2}<{:.2} | fires:{} | win:{}-{}",
                if self.cfg.dual_channel_templates {
                    self.readout_clean
                        .templates_ready(self.cfg.min_template_count)
                        .min(
                            self.readout_perturbed
                                .templates_ready(self.cfg.min_template_count),
                        )
                } else {
                    self.readout_clean
                        .templates_ready(self.cfg.min_template_count)
                },
                self.cfg.min_ready_digits,
                self.cfg.warmup_windows.saturating_sub(self.total_windows),
                out.confidence,
                self.effective_confidence_floor,
                sig.total_fires,
                sig.tick_start,
                sig.tick_end
            )),
        };

        let confidence = out.predicted_digit.map(|_| out.confidence);
        self.last_output = Some(out);

        EffectorEmit {
            output_note: note,
            confidence,
            feedback_waves: Vec::new(),
        }
    }
}
