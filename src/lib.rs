//! RTL Optimizer — optimization passes for hardware description
//! Constant folding, common subexpression elimination, dead code elimination,
//! and pipeline optimization for Verilog/VHDL generation.

use std::collections::{HashMap, HashSet};

/// An RTL operation in the intermediate representation
#[derive(Debug, Clone, PartialEq)]
pub enum RtlOp {
    Add { a: String, b: String, out: String },
    Sub { a: String, b: String, out: String },
    Mul { a: String, b: String, out: String },
    ShiftLeft { a: String, b: String, out: String },
    ShiftRight { a: String, b: String, out: String },
    And { a: String, b: String, out: String },
    Or { a: String, b: String, out: String },
    Xor { a: String, b: String, out: String },
    Not { a: String, out: String },
    Mux { sel: String, a: String, b: String, out: String },
    Reg { input: String, out: String },
    Const { value: i64, width: u32, out: String },
    Wire { input: String, out: String },
    Noop { out: String },
}

/// A signal in the RTL graph
#[derive(Debug, Clone)]
pub struct Signal {
    pub name: String,
    pub width: u32,
    pub is_const: bool,
    pub const_value: Option<i64>,
    pub drivers: Vec<String>, // which ops produce this signal
    pub uses: Vec<String>,    // which ops consume this signal
    pub alive: bool,
}

/// An optimization pass
pub trait OptimizationPass {
    fn name(&self) -> &str;
    fn run(&self, ops: &mut Vec<RtlOp>, signals: &mut HashMap<String, Signal>) -> PassResult;
}

#[derive(Debug, Clone)]
pub struct PassResult {
    pub ops_removed: usize,
    pub ops_modified: usize,
    pub signals_removed: usize,
    pub ops_before: usize,
    pub ops_after: usize,
}

/// Constant folding — evaluate operations on constant inputs at compile time
pub struct ConstantFoldPass;

impl OptimizationPass for ConstantFoldPass {
    fn name(&self) -> &str { "constant_fold" }

    fn run(&self, ops: &mut Vec<RtlOp>, signals: &mut HashMap<String, Signal>) -> PassResult {
        let ops_before = ops.len();
        let mut removed = 0;
        let mut modified = 0;
        
        let const_signals: HashMap<String, i64> = signals.iter()
            .filter(|(_, s)| s.is_const && s.const_value.is_some())
            .map(|(n, s)| (n.clone(), s.const_value.unwrap()))
            .collect();
        
        let mut new_ops = vec![];
        
        for op in ops.iter() {
            let folded = match op {
                RtlOp::Add { a, b, out } => {
                    if let (Some(va), Some(vb)) = (const_signals.get(a), const_signals.get(b)) {
                        Some(RtlOp::Const { value: va.wrapping_add(*vb), width: signals.get(out).map_or(32, |s| s.width), out: out.clone() })
                    } else { None }
                }
                RtlOp::Sub { a, b, out } => {
                    if let (Some(va), Some(vb)) = (const_signals.get(a), const_signals.get(b)) {
                        Some(RtlOp::Const { value: va.wrapping_sub(*vb), width: signals.get(out).map_or(32, |s| s.width), out: out.clone() })
                    } else { None }
                }
                RtlOp::Mul { a, b, out } => {
                    if let (Some(va), Some(vb)) = (const_signals.get(a), const_signals.get(b)) {
                        Some(RtlOp::Const { value: va.wrapping_mul(*vb), width: signals.get(out).map_or(32, |s| s.width), out: out.clone() })
                    } else { None }
                }
                RtlOp::And { a, b, out } => {
                    if let (Some(va), Some(vb)) = (const_signals.get(a), const_signals.get(b)) {
                        Some(RtlOp::Const { value: va & vb, width: signals.get(out).map_or(32, |s| s.width), out: out.clone() })
                    } else { None }
                }
                RtlOp::Or { a, b, out } => {
                    if let (Some(va), Some(vb)) = (const_signals.get(a), const_signals.get(b)) {
                        Some(RtlOp::Const { value: va | vb, width: signals.get(out).map_or(32, |s| s.width), out: out.clone() })
                    } else { None }
                }
                RtlOp::Xor { a, b, out } => {
                    if let (Some(va), Some(vb)) = (const_signals.get(a), const_signals.get(b)) {
                        Some(RtlOp::Const { value: va ^ vb, width: signals.get(out).map_or(32, |s| s.width), out: out.clone() })
                    } else { None }
                }
                RtlOp::ShiftLeft { a, b, out } => {
                    if let (Some(va), Some(vb)) = (const_signals.get(a), const_signals.get(b)) {
                        Some(RtlOp::Const { value: va.wrapping_shl(*vb as u32), width: signals.get(out).map_or(32, |s| s.width), out: out.clone() })
                    } else { None }
                }
                RtlOp::ShiftRight { a, b, out } => {
                    if let (Some(va), Some(vb)) = (const_signals.get(a), const_signals.get(b)) {
                        Some(RtlOp::Const { value: va.wrapping_shr(*vb as u32), width: signals.get(out).map_or(32, |s| s.width), out: out.clone() })
                    } else { None }
                }
                RtlOp::Not { a, out } => {
                    if let Some(va) = const_signals.get(a) {
                        Some(RtlOp::Const { value: !va, width: signals.get(out).map_or(32, |s| s.width), out: out.clone() })
                    } else { None }
                }
                RtlOp::Mux { sel, a, b, out } => {
                    if let Some(&vs) = const_signals.get(sel) {
                        let val = if vs != 0 { const_signals.get(a).copied().unwrap_or(0) }
                                    else { const_signals.get(b).copied().unwrap_or(0) };
                        Some(RtlOp::Const { value: val, width: signals.get(out).map_or(32, |s| s.width), out: out.clone() })
                    } else { None }
                }
                RtlOp::Wire { input, out } => {
                    if let Some(&vi) = const_signals.get(input) {
                        Some(RtlOp::Const { value: vi, width: signals.get(out).map_or(32, |s| s.width), out: out.clone() })
                    } else { None }
                }
                _ => None,
            };
            
            if let Some(new_op) = folded {
                // Update signal to be const
                if let Some(s) = signals.get_mut(match op {
                    RtlOp::Add { out, .. } | RtlOp::Sub { out, .. } | RtlOp::Mul { out, .. }
                    | RtlOp::And { out, .. } | RtlOp::Or { out, .. } | RtlOp::Xor { out, .. }
                    | RtlOp::ShiftLeft { out, .. } | RtlOp::ShiftRight { out, .. }
                    | RtlOp::Mux { out, .. } | RtlOp::Wire { out, .. }
                    | RtlOp::Const { out, .. } | RtlOp::Reg { out, .. }
                    | RtlOp::Noop { out } => out,
                    RtlOp::Not { out, .. } => out,
                }) {
                    if let RtlOp::Const { value, .. } = &new_op {
                        s.is_const = true;
                        s.const_value = Some(*value);
                    }
                }
                modified += 1;
                new_ops.push(new_op);
            } else {
                new_ops.push(op.clone());
            }
        }
        
        // Simplify wire-to-wire chains and noop removal
        new_ops.retain(|op| !matches!(op, RtlOp::Noop { .. }));
        
        let ops_after = new_ops.len();
        *ops = new_ops;
        
        PassResult { ops_removed: removed, ops_modified: modified,
            signals_removed: 0, ops_before, ops_after }
    }
}

/// Dead code elimination — remove signals and ops with no live uses
pub struct DeadCodeElimPass;

impl OptimizationPass for DeadCodeElimPass {
    fn name(&self) -> &str { "dead_code_elim" }

    fn run(&self, ops: &mut Vec<RtlOp>, signals: &mut HashMap<String, Signal>) -> PassResult {
        let ops_before = ops.len();
        
        // Find outputs (used externally, never consumed)
        let outputs: HashSet<String> = signals.iter()
            .filter(|(_, s)| s.uses.is_empty())
            .map(|(n, _)| n.clone())
            .collect();
        
        // Find all signals that feed outputs
        let mut live = outputs.clone();
        let mut changed = true;
        while changed {
            changed = false;
            for op in ops.iter() {
                let producers = match op {
                    RtlOp::Add { a, b, out, .. } | RtlOp::Sub { a, b, out, .. }
                    | RtlOp::Mul { a, b, out, .. } | RtlOp::And { a, b, out, .. }
                    | RtlOp::Or { a, b, out, .. } | RtlOp::Xor { a, b, out, .. }
                    | RtlOp::ShiftLeft { a, b, out, .. } | RtlOp::ShiftRight { a, b, out, .. }
                    | RtlOp::Mux { a, b, out, sel, .. } => vec![a, b, sel],
                    RtlOp::Not { a, out } | RtlOp::Wire { input: a, out }
                    | RtlOp::Reg { input: a, out } => vec![a],
                    RtlOp::Const { out, .. } | RtlOp::Noop { out } => vec![],
                };
                
                let out_name = match op {
                    RtlOp::Add { out, .. } | RtlOp::Sub { out, .. } | RtlOp::Mul { out, .. }
                    | RtlOp::And { out, .. } | RtlOp::Or { out, .. } | RtlOp::Xor { out, .. }
                    | RtlOp::ShiftLeft { out, .. } | RtlOp::ShiftRight { out, .. }
                    | RtlOp::Mux { out, .. } | RtlOp::Not { out, .. } | RtlOp::Wire { out, .. }
                    | RtlOp::Reg { out, .. } | RtlOp::Const { out, .. }
                    | RtlOp::Noop { out } => out,
                };
                
                if live.contains(out_name) {
                    for p in producers {
                        if !live.contains(p) {
                            live.insert(p.clone());
                            changed = true;
                        }
                    }
                }
            }
        }
        
        // Remove dead ops
        let new_ops: Vec<RtlOp> = ops.iter().filter(|op| {
            let out = match op {
                RtlOp::Add { out, .. } | RtlOp::Sub { out, .. } | RtlOp::Mul { out, .. }
                | RtlOp::And { out, .. } | RtlOp::Or { out, .. } | RtlOp::Xor { out, .. }
                | RtlOp::ShiftLeft { out, .. } | RtlOp::ShiftRight { out, .. }
                | RtlOp::Mux { out, .. } | RtlOp::Not { out, .. } | RtlOp::Wire { out, .. }
                | RtlOp::Reg { out, .. } | RtlOp::Const { out, .. }
                | RtlOp::Noop { out } => out.as_str(),
            };
            live.contains(out)
        }).cloned().collect();
        
        let removed = ops_before - new_ops.len();
        *ops = new_ops;
        
        PassResult { ops_removed: removed, ops_modified: 0,
            signals_removed: 0, ops_before, ops_after: ops.len() }
    }
}

/// CSE — Common subexpression elimination
pub struct CSEPass;

impl OptimizationPass for CSEPass {
    fn name(&self) -> &str { "cse" }

    fn run(&self, ops: &mut Vec<RtlOp>, signals: &mut HashMap<String, Signal>) -> PassResult {
        let ops_before = ops.len();
        let mut modified = 0;
        let mut expr_map: HashMap<String, String> = HashMap::new(); // expr -> first output signal
        
        let mut new_ops = vec![];
        
        for op in ops.iter() {
            // Build expression key (exclude output)
            let expr_key = match op {
                RtlOp::Add { a, b, .. } => format!("add({},{})", a, b),
                RtlOp::Sub { a, b, .. } => format!("sub({},{})", a, b),
                RtlOp::Mul { a, b, .. } => format!("mul({},{})", a, b),
                RtlOp::ShiftLeft { a, b, .. } => format!("shl({},{})", a, b),
                RtlOp::ShiftRight { a, b, .. } => format!("shr({},{})", a, b),
                RtlOp::And { a, b, .. } => format!("and({},{})", a, b),
                RtlOp::Or { a, b, .. } => format!("or({},{})", a, b),
                RtlOp::Xor { a, b, .. } => format!("xor({},{})", a, b),
                RtlOp::Not { a, .. } => format!("not({})", a),
                _ => {
                    new_ops.push(op.clone());
                    continue;
                }
            };
            
            if let Some(existing) = expr_map.get(&expr_key) {
                // Replace with wire from existing
                let out = match op {
                    RtlOp::Add { out, .. } | RtlOp::Sub { out, .. } | RtlOp::Mul { out, .. }
                    | RtlOp::ShiftLeft { out, .. } | RtlOp::ShiftRight { out, .. }
                    | RtlOp::And { out, .. } | RtlOp::Or { out, .. } | RtlOp::Xor { out, .. }
                    | RtlOp::Not { out, .. } => out,
                    _ => continue,
                };
                new_ops.push(RtlOp::Wire { input: existing.clone(), out: out.clone() });
                modified += 1;
            } else {
                let out = match op {
                    RtlOp::Add { out, .. } | RtlOp::Sub { out, .. } | RtlOp::Mul { out, .. }
                    | RtlOp::ShiftLeft { out, .. } | RtlOp::ShiftRight { out, .. }
                    | RtlOp::And { out, .. } | RtlOp::Or { out, .. } | RtlOp::Xor { out, .. }
                    | RtlOp::Not { out, .. } => out,
                    _ => continue,
                };
                expr_map.insert(expr_key, out.clone());
                new_ops.push(op.clone());
            }
        }
        
        *ops = new_ops;
        PassResult { ops_removed: 0, ops_modified: modified,
            signals_removed: 0, ops_before, ops_after: ops.len() }
    }
}

/// Pipeline optimizer — insert pipeline registers for timing
pub struct PipelinePass {
    pub target_freq_mhz: u32,
    pub max_combinational_depth: u32,
}

impl PipelinePass {
    pub fn new(freq_mhz: u32) -> Self {
        Self { target_freq_mhz: freq_mhz, max_combinational_depth: (1000 / freq_mhz.max(1)) }
    }
}

impl OptimizationPass for PipelinePass {
    fn name(&self) -> &str { "pipeline" }

    fn run(&self, ops: &mut Vec<RtlOp>, signals: &mut HashMap<String, Signal>) -> PassResult {
        let ops_before = ops.len();
        let mut insertions = 0;
        
        // Count combinational depth between registers
        let mut depth = 0u32;
        let mut new_ops = vec![];
        
        for op in ops.iter() {
            match op {
                RtlOp::Reg { .. } => { depth = 0; new_ops.push(op.clone()); }
                RtlOp::Const { .. } | RtlOp::Wire { .. } => { new_ops.push(op.clone()); }
                _ => {
                    depth += 1;
                    if depth > self.max_combinational_depth {
                        // Insert pipeline register
                        let out = match op {
                            RtlOp::Add { out, .. } | RtlOp::Sub { out, .. } | RtlOp::Mul { out, .. }
                            | RtlOp::And { out, .. } | RtlOp::Or { out, .. } | RtlOp::Xor { out, .. }
                            | RtlOp::ShiftLeft { out, .. } | RtlOp::ShiftRight { out, .. }
                            | RtlOp::Mux { out, .. } | RtlOp::Not { out, .. } => out.clone(),
                            RtlOp::Reg { .. } | RtlOp::Const { .. } | RtlOp::Wire { .. }
                            | RtlOp::Noop { .. } => continue,
                        };
                        let pipe_out = format!("{}_pipe", out);
                        new_ops.push(RtlOp::Reg { input: out.clone(), out: pipe_out.clone() });
                        insertions += 1;
                        depth = 0;
                    }
                    new_ops.push(op.clone());
                }
            }
        }
        
        *ops = new_ops;
        PassResult { ops_removed: 0, ops_modified: insertions,
            signals_removed: 0, ops_before, ops_after: ops.len() }
    }
}

/// Optimization pipeline — runs multiple passes
pub struct OptimizationPipeline {
    passes: Vec<Box<dyn OptimizationPass>>,
}

impl OptimizationPipeline {
    pub fn new() -> Self { Self { passes: vec![] } }

    pub fn add_pass(&mut self, pass: Box<dyn OptimizationPass>) -> &mut Self {
        self.passes.push(pass);
        self
    }

    pub fn build_default(freq_mhz: u32) -> Self {
        let mut p = Self::new();
        p.add_pass(Box::new(ConstantFoldPass));
        p.add_pass(Box::new(CSEPass));
        p.add_pass(Box::new(DeadCodeElimPass));
        p.add_pass(Box::new(ConstantFoldPass)); // second pass catches more
        p.add_pass(Box::new(PipelinePass::new(freq_mhz)));
        p
    }

    pub fn run_all(&self, ops: &mut Vec<RtlOp>, signals: &mut HashMap<String, Signal>) -> Vec<PassResult> {
        self.passes.iter().map(|p| p.run(ops, signals)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_signal(name: &str, width: u32) -> Signal {
        Signal { name: name.to_string(), width, is_const: false, const_value: None,
            drivers: vec![], uses: vec![], alive: true }
    }

    fn make_const_signal(name: &str, value: i64) -> Signal {
        Signal { name: name.to_string(), width: 32, is_const: true, const_value: Some(value),
            drivers: vec![], uses: vec![], alive: true }
    }

    #[test]
    fn test_constant_fold() {
        let mut ops = vec![
            RtlOp::Const { value: 5, width: 32, out: "a".to_string() },
            RtlOp::Const { value: 3, width: 32, out: "b".to_string() },
            RtlOp::Add { a: "a".to_string(), b: "b".to_string(), out: "c".to_string() },
        ];
        let mut signals = HashMap::new();
        signals.insert("a".to_string(), make_const_signal("a", 5));
        signals.insert("b".to_string(), make_const_signal("b", 3));
        signals.insert("c".to_string(), make_signal("c", 32));
        
        let pass = ConstantFoldPass;
        let result = pass.run(&mut ops, &mut signals);
        assert_eq!(result.ops_modified, 1);
        // The add should now be a const
        assert!(ops.iter().any(|op| matches!(op, RtlOp::Const { value: 8, .. })));
    }

    #[test]
    fn test_mux_fold() {
        let mut ops = vec![
            RtlOp::Const { value: 1, width: 1, out: "sel".to_string() },
            RtlOp::Const { value: 10, width: 32, out: "a".to_string() },
            RtlOp::Const { value: 20, width: 32, out: "b".to_string() },
            RtlOp::Mux { sel: "sel".to_string(), a: "a".to_string(), b: "b".to_string(), out: "out".to_string() },
        ];
        let mut signals = HashMap::new();
        signals.insert("sel".to_string(), make_const_signal("sel", 1));
        signals.insert("a".to_string(), make_const_signal("a", 10));
        signals.insert("b".to_string(), make_const_signal("b", 20));
        signals.insert("out".to_string(), make_signal("out", 32));
        
        ConstantFoldPass.run(&mut ops, &mut signals);
        assert!(ops.iter().any(|op| matches!(op, RtlOp::Const { value: 10, .. })));
    }

    #[test]
    fn test_dce() {
        let mut ops = vec![
            RtlOp::Const { value: 42, width: 32, out: "used".to_string() },
            RtlOp::Const { value: 99, width: 32, out: "dead".to_string() },
            RtlOp::Add { a: "used".to_string(), b: "used".to_string(), out: "result".to_string() },
        ];
        let mut signals = HashMap::new();
        signals.insert("used".to_string(), make_signal("used", 32));
        signals.insert("dead".to_string(), make_signal("dead", 32));
        signals.insert("result".to_string(), make_signal("result", 32));
        
        let result = DeadCodeElimPass.run(&mut ops, &mut signals);
        assert!(result.ops_removed >= 1);
        assert!(!ops.iter().any(|op| matches!(op, RtlOp::Const { out, .. } if out == "dead")));
    }

    #[test]
    fn test_cse() {
        let mut ops = vec![
            RtlOp::Const { value: 5, width: 32, out: "a".to_string() },
            RtlOp::Const { value: 3, width: 32, out: "b".to_string() },
            RtlOp::Add { a: "a".to_string(), b: "b".to_string(), out: "c1".to_string() },
            RtlOp::Add { a: "a".to_string(), b: "b".to_string(), out: "c2".to_string() },
        ];
        let mut signals = HashMap::new();
        for n in &["a", "b", "c1", "c2"] { signals.insert(n.to_string(), make_signal(n, 32)); }
        
        let result = CSEPass.run(&mut ops, &mut signals);
        assert_eq!(result.ops_modified, 1);
        assert!(ops.iter().any(|op| matches!(op, RtlOp::Wire { input, .. } if input == "c1")));
    }

    #[test]
    fn test_pipeline() {
        let mut ops = vec![
            RtlOp::Add { a: "a".to_string(), b: "b".to_string(), out: "c".to_string() },
            RtlOp::Mul { a: "c".to_string(), b: "d".to_string(), out: "e".to_string() },
        ];
        let mut signals = HashMap::new();
        for n in &["a", "b", "c", "d", "e"] { signals.insert(n.to_string(), make_signal(n, 32)); }
        
        let pass = PipelinePass::new(500); // 500MHz = max 2ns depth
        let result = pass.run(&mut ops, &mut signals);
        assert!(result.ops_modified >= 1);
    }

    #[test]
    fn test_full_pipeline() {
        let mut ops = vec![
            RtlOp::Const { value: 5, width: 32, out: "a".to_string() },
            RtlOp::Const { value: 3, width: 32, out: "b".to_string() },
            RtlOp::Add { a: "a".to_string(), b: "b".to_string(), out: "c".to_string() },
            RtlOp::Const { value: 99, width: 32, out: "dead".to_string() },
            RtlOp::Add { a: "a".to_string(), b: "b".to_string(), out: "d".to_string() },
        ];
        let mut signals = HashMap::new();
        for n in &["a", "b", "c", "d", "dead"] { signals.insert(n.to_string(), make_signal(n, 32)); }
        
        let pipeline = OptimizationPipeline::build_default(1000);
        let results = pipeline.run_all(&mut ops, &mut signals);
        assert!(results.iter().any(|r| r.ops_modified > 0 || r.ops_removed > 0));
    }
}
