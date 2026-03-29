//! # brain-sim
//!
//! 可执行入口——`brain_runner::advance_universe` + `TickStimulus` + 观测（LAWS §6.1, §6.3）

mod stimulus_stdout;

use brain_constants::PhysicsConstants;
use brain_core::Universe;
use brain_effector_digit::{DigitCyclingEffector, DigitEffectorConfig};
use brain_observer::{EvaluationChain, UniverseSnapshot};
use brain_runner::advance_universe_with_effector;
use brain_transducer_visual::{DigitCyclingVisualStimulus, DigitVisualStimulusConfig};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};
use stimulus_stdout::StdoutWithStimulusNote;

/// 与宇宙主种子错开，专用于像素扰动 RNG（可复现）
const STIMULUS_RNG_SALT: u64 = 0x9E37_79B9_97F4_A7C5;

fn parse_cli_value<T: std::str::FromStr>(args: &[String], key: &str) -> Option<T> {
    args.iter()
        .position(|a| a == key)
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse::<T>().ok())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("╔══════════════════════════════════════════════════╗");
    println!("║          Brain - 神经宇宙模拟器 v0.1.0          ║");
    println!("║  brain-runner + DigitCyclingVisualStimulus       ║");
    println!("╚══════════════════════════════════════════════════╝");
    println!();

    let use_default = args.iter().any(|a| a == "--default");
    let (constants, seed) = if use_default {
        println!("[常数模式] 使用基准默认值");
        let constants = PhysicsConstants::default();
        constants.print_table(0);
        println!();
        (constants, 42u64)
    } else {
        let constants_seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let mut constants_rng = ChaCha8Rng::seed_from_u64(constants_seed);
        let constants = PhysicsConstants::randomize(&mut constants_rng);
        println!("[常数模式] 随机生成 (传入 --default 使用基准值)");
        constants.print_table(constants_seed);
        println!();
        (constants, constants_seed.wrapping_add(1))
    };
    let mut universe = Universe::new(constants, seed);

    let stimulus_config = DigitVisualStimulusConfig {
        ticks_per_digit: 40,
        perturb_after_tick: 24000,
        additive_noise_half_amplitude: 0.12,
    };

    let mut stimulus = DigitCyclingVisualStimulus::new(
        &universe.constants,
        seed.wrapping_add(STIMULUS_RNG_SALT),
        stimulus_config.clone(),
    );

    println!("宇宙已创建：");
    println!("  - 空间半径: {}", universe.constants.space_radius);
    println!("  - 递质类型数: {}", universe.constants.n_transmitter_types);
    println!("  - 初始神经元: {}", universe.entities.neuron_count());
    println!("  - 初始突触: {}", universe.entities.synapse_count());
    println!("  - 初始能量储备: {}", universe.metabolism.energy_pool);
    println!("  - 随机种子: {}", seed);
    println!();
    println!(
        "外部刺激：5×5 数字 0–9，每 {} tick 换数；自 tick {} 起像素加性噪声 ±{}",
        stimulus_config.ticks_per_digit,
        stimulus_config.perturb_after_tick,
        stimulus_config.additive_noise_half_amplitude
    );
    println!();

    let mut stdout_obs = StdoutWithStimulusNote::new(50);
    let mut eval_chain = EvaluationChain::new(&universe.constants);
    let mut eff_cfg = DigitEffectorConfig::default();
    if let Some(v) = parse_cli_value::<u64>(&args, "--eff-min-template") {
        eff_cfg.min_template_count = v.max(1);
    }
    if let Some(v) = parse_cli_value::<usize>(&args, "--eff-min-ready") {
        eff_cfg.min_ready_digits = v.clamp(1, 10);
    }
    if let Some(v) = parse_cli_value::<f32>(&args, "--eff-conf-floor") {
        eff_cfg.confidence_floor = v.clamp(0.0, 1.0);
    }
    if args.iter().any(|a| a == "--eff-fixed-conf") {
        eff_cfg.adaptive_confidence = false;
    }
    if let Some(v) = parse_cli_value::<f32>(&args, "--eff-adaptive-q") {
        eff_cfg.adaptive_quantile = v.clamp(0.05, 0.95);
    }
    if let Some(v) = parse_cli_value::<usize>(&args, "--eff-adaptive-window") {
        eff_cfg.adaptive_window = v.max(8);
    }
    if let Some(v) = parse_cli_value::<u64>(&args, "--eff-warmup-windows") {
        eff_cfg.warmup_windows = v;
    }
    if args.iter().any(|a| a == "--eff-single-template") {
        eff_cfg.dual_channel_templates = false;
    }
    if let Some(v) = parse_cli_value::<f32>(&args, "--eff-blend-clean") {
        eff_cfg.blend_clean_weight = v.clamp(0.0, 1.0);
    }
    if let Some(v) = parse_cli_value::<f32>(&args, "--eff-blend-perturbed") {
        eff_cfg.blend_perturbed_weight = v.clamp(0.0, 1.0);
    }
    if args.iter().any(|a| a == "--eff-no-cross-bootstrap") {
        eff_cfg.bootstrap_cross_channel_training = false;
    }
    if args.iter().any(|a| a == "--eff-train-clean-only") {
        eff_cfg.train_on_perturbed = false;
    }
    if args.iter().any(|a| a == "--eff-score-clean-only") {
        eff_cfg.score_on_perturbed = false;
    }

    let mut digit_effector = DigitCyclingEffector::new_with_config(
        &universe.constants,
        stimulus_config.ticks_per_digit,
        3,
        eff_cfg.clone(),
    );
    eval_chain.update_centroid(&universe.entities);

    println!(
        "读回配置：min_template={} | min_ready={} | conf_floor={:.2} | adaptive={} (q={:.2}, win={}) | warmup_windows={} | dual_channel={} (clean_w={:.2}, pert_w={:.2}, cross_bootstrap={}) | train_perturbed={} | score_perturbed={}",
        eff_cfg.min_template_count,
        eff_cfg.min_ready_digits,
        eff_cfg.confidence_floor,
        eff_cfg.adaptive_confidence,
        eff_cfg.adaptive_quantile,
        eff_cfg.adaptive_window,
        eff_cfg.warmup_windows,
        eff_cfg.dual_channel_templates,
        eff_cfg.blend_clean_weight,
        eff_cfg.blend_perturbed_weight,
        eff_cfg.bootstrap_cross_channel_training,
        eff_cfg.train_on_perturbed,
        eff_cfg.score_on_perturbed
    );
    println!();

    // 运行足够多轮以收集评估数据。
    // 评估链在数字从 9 切换到 0 时才记作“完成 1 轮”，因此需要 +1 tick
    // 才能让 10 轮完整闭环都被计入统计。
    let ticks_per_cycle = stimulus_config.ticks_per_digit as u64 * 10; // 400
    let target_completed_rounds = parse_cli_value::<u64>(&args, "--rounds").unwrap_or(10);
    let total_ticks = target_completed_rounds * ticks_per_cycle + 1;
    println!(
        "开始模拟 {} tick（目标完成 {} 轮 0-9 循环）...",
        total_ticks, target_completed_rounds
    );
    println!("─────────────────────────────────────────────────────────────────────────────────────────────────────────");

    let mut last_round = 0u32;

    for _ in 0..total_ticks {
        let meta =
            advance_universe_with_effector(&mut universe, &mut stimulus, &mut digit_effector);

        // 喂入评估链
        eval_chain.feed_tick(
            &universe.last_fire_events,
            universe.current_tick.saturating_sub(1), // tick() 已 +1
            meta.observe_note.as_deref(),
        );

        let stats = universe.stats();
        let snapshot = UniverseSnapshot {
            tick: stats.tick,
            neuron_count: stats.neuron_count,
            synapse_count: stats.synapse_count,
            energy_pool: stats.energy_pool,
            metabolic_state: stats.metabolic_state,
            net_flux: stats.net_flux,
            active_waves: stats.active_waves,
            fire_count: stats.fire_count,
        };

        stdout_obs.print(
            &snapshot,
            meta.observe_note.as_deref(),
            meta.effector_output_note.as_deref(),
        );

        if universe.current_tick % 50 == 0 {
            universe.reset_fire_counter();
        }

        // 每轮结束时更新质心并打印评估报告
        let current_round = eval_chain.current_round();
        if current_round > last_round {
            eval_chain.update_centroid(&universe.entities);
            let report = eval_chain.generate_report(&universe.entities, &snapshot);
            report.print();

            let stats = digit_effector.stats();
            println!("\n── Effector 读出 ──");
            println!(
                "  窗口: {} | 含真值: {} | 决策: {} | 拒判: {} | 预热剩余: {} | 覆盖率: {:.2}%",
                stats.total_windows,
                stats.total_ground_truth,
                stats.decided,
                stats.abstained,
                stats.warmup_remaining,
                stats.coverage * 100.0,
            );
            println!(
                "  已评分: {} | 正确: {} | 决策准确率: {:.2}% | 总体准确率: {:.2}% | 模板就绪数: {} (clean={}, pert={})",
                stats.total_scored,
                stats.correct,
                stats.accuracy_on_decided * 100.0,
                stats.overall_accuracy * 100.0,
                stats.templates_ready,
                stats.templates_ready_clean,
                stats.templates_ready_perturbed
            );
            println!(
                "  当前有效拒判阈值(conf floor): {:.3}",
                stats.effective_confidence_floor
            );
            let tpl = stats
                .template_counts
                .iter()
                .map(|v| format!("{:>2}", v))
                .collect::<Vec<_>>()
                .join(" ");
            println!("  模板计数(0-9): {}", tpl);
            let tpl_clean = stats
                .template_counts_clean
                .iter()
                .map(|v| format!("{:>2}", v))
                .collect::<Vec<_>>()
                .join(" ");
            let tpl_pert = stats
                .template_counts_perturbed
                .iter()
                .map(|v| format!("{:>2}", v))
                .collect::<Vec<_>>()
                .join(" ");
            println!("  模板计数-clean(0-9): {}", tpl_clean);
            println!("  模板计数-pert(0-9):  {}", tpl_pert);
            println!("  混淆矩阵(行=真值, 列=预测):");
            for row in 0..10 {
                let line = stats.confusion[row]
                    .iter()
                    .map(|v| format!("{:>4}", v))
                    .collect::<Vec<_>>()
                    .join(" ");
                println!("    {} | {}", row, line);
            }
            println!("  按数字准确率:");
            for d in 0..10 {
                let total = stats.per_digit_total[d];
                let correct = stats.per_digit_correct[d];
                let acc = if total > 0 {
                    correct as f64 / total as f64 * 100.0
                } else {
                    0.0
                };
                println!("    d{}: {:>3}/{:<3} ({:>6.2}%)", d, correct, total, acc);
            }

            last_round = current_round;
        }

        let _ = std::io::stdout().flush();
    }

    println!("─────────────────────────────────────────────────────────────────────────────────────────────────────────");
    println!();

    let final_stats = universe.stats();
    println!("模拟完成！最终状态：");
    println!("  - 总 tick: {}", final_stats.tick);
    println!("  - 神经元数: {}", final_stats.neuron_count);
    println!("  - 突触数: {}", final_stats.synapse_count);
    println!("  - 能量池: {:.2}", final_stats.energy_pool);
    println!("  - 活跃波动: {}", final_stats.active_waves);
}
