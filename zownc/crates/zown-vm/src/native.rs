//! Hooks the Cranelift backend uses to drive a `Vm`. Block bodies run as native
//! functions. `??` reads a block's instruction shape; `at`, `gr`, and the vector
//! constructors call the native function. Values and words stay on this VM so
//! the two executions cannot drift.

use zown_ast::{Node, NodeKind, Pos};

use super::error::{RunError, BOUNDS, NOT_CALLABLE, NO_MATCH, STACK_OVERFLOW, TYPE_MISMATCH};
use super::value::{Res, VecVal};
use super::{Value, Vm, MAX_OVERFLOW_CATCHES};

/// One instruction of a compiled block, kept so `??` can read patterns.
/// The tree-walker still uses the AST; this is the native block's shape.
#[derive(Clone, Debug)]
pub enum NatOp {
    Int(i64),
    Float(f64),
    Str(String),
    Name(String),
    Op(String),
    Block(u32),
    Cap(String),
    Bind(String),
    Move(String),
}

impl Vm {
    pub fn apply_op(&mut self, op: &str) -> Result<(), RunError> {
        self.pos = None;
        self.exec_op(op)
    }

    pub fn apply_name(&mut self, name: &str) -> Result<(), RunError> {
        self.pos = None;
        self.exec_name(name)
    }

    pub fn apply_bind(&mut self, name: &str) -> Result<(), RunError> {
        self.pos = None;
        let v = self.pop(&format!(":{name}"))?;
        self.env.insert(name.to_string(), v);
        Ok(())
    }

    pub fn apply_move(&mut self, name: &str) -> Result<(), RunError> {
        self.pos = None;
        self.exec_move(name)
    }

    /// `cond [then] [else] ?` for native block values.
    pub fn apply_select(&mut self) -> Result<(), RunError> {
        self.pos = None;
        let els = self.pop_block_value("?")?;
        let then = self.pop_block_value("?")?;
        let cond = self.pop("?")?;
        self.push(if cond.truthy() { then } else { els });
        Ok(())
    }

    pub fn pop_truthy(&mut self, op: &str) -> Result<bool, RunError> {
        self.pos = None;
        Ok(self.pop(op)?.truthy())
    }

    pub fn pop_func_id(&mut self, op: &str) -> Result<u32, RunError> {
        self.pos = None;
        match self.pop(op)? {
            Value::Func { id, .. } => Ok(id),
            other => {
                let tn = other.type_name();
                Err(self.err(
                    NOT_CALLABLE,
                    format!("`{op}` expected a block, got {tn}"),
                    Some(op.to_string()),
                    "wrap the code in [ ... ] to make a block",
                ))
            }
        }
    }

    fn pop_block_value(&mut self, op: &str) -> Result<Value, RunError> {
        let v = self.pop(op)?;
        match v {
            Value::Func { .. } | Value::Block(_) => Ok(v),
            other => {
                let tn = other.type_name();
                Err(self.err(
                    NOT_CALLABLE,
                    format!("`{op}` expected a block, got {tn}"),
                    Some(op.to_string()),
                    "wrap the code in [ ... ] to make a block",
                ))
            }
        }
    }
}

impl Vm {
    pub fn is_bound(&self, name: &str) -> bool {
        self.env.contains_key(name)
    }

    pub fn pop_value(&mut self, op: &str) -> Result<Value, RunError> {
        self.pop(op)
    }

    pub fn pop_cap_name(&mut self, op: &str) -> Result<String, RunError> {
        self.pop_cap(op)
    }

    pub fn push_value(&mut self, v: Value) {
        self.push(v);
    }

    pub fn take_stack(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.stack)
    }

    pub fn set_stack(&mut self, stack: Vec<Value>) {
        self.stack = stack;
    }

    /// Record `name` as held. Returns whether this grant newly added it.
    /// `cap [body] gr`, or `cap N [body] gr` when an int sits under the block.
    pub fn begin_grant(&mut self) -> Result<(String, bool), RunError> {
        let budget = match self.stack.last() {
            Some(Value::Int(_)) => match self.pop("gr")? {
                Value::Int(n) if n >= 0 => Some(n),
                Value::Int(_) => {
                    return Err(self.err(
                        TYPE_MISMATCH,
                        "`gr` budget must be >= 0".into(),
                        Some("gr".into()),
                        "a budget is a use count for this grant",
                    ))
                }
                _ => unreachable!(),
            },
            _ => None,
        };
        let name = self.pop_cap_name("gr")?;
        let fresh = self.hold_cap(name.clone());
        self.budget.entry(name.clone()).or_default().push(budget);
        Ok((name, fresh))
    }

    pub fn end_grant(&mut self, name: &str, fresh: bool) {
        if let Some(layers) = self.budget.get_mut(name) {
            layers.pop();
        }
        if fresh {
            self.drop_cap(name);
        }
    }

    pub fn hold_cap(&mut self, name: String) -> bool {
        self.caps.insert(name)
    }

    pub fn drop_cap(&mut self, name: &str) {
        self.caps.remove(name);
    }

    /// Wrap an `at` body. The outer stack is already restored; `produced` is
    /// what the body left, and `failed` is the fault `at` turns into `err`.
    pub fn seal_attempt(
        &mut self,
        produced: Vec<Value>,
        failed: Option<RunError>,
    ) -> Result<(), RunError> {
        match failed {
            Some(e) => {
                if e.code == STACK_OVERFLOW {
                    self.overflow_catches += 1;
                    if self.overflow_catches > MAX_OVERFLOW_CATCHES {
                        return Err(e);
                    }
                }
                self.push(Value::Res(Res {
                    ok: false,
                    val: Box::new(Value::Str(e.code.to_string())),
                }));
                Ok(())
            }
            None if produced.len() == 1 => {
                let val = produced.into_iter().next().unwrap();
                self.push(Value::Res(Res {
                    ok: true,
                    val: Box::new(val),
                }));
                Ok(())
            }
            None => Err(self.err(
                BOUNDS,
                format!(
                    "`ty` body must leave exactly one value, left {}",
                    produced.len()
                ),
                Some("ty".into()),
                "bind inputs first (5 :x) and leave the single result on the stack",
            )),
        }
    }

    pub fn build_vec(
        &mut self,
        name: &'static str,
        count: usize,
        is_float: bool,
        signed: bool,
        bits: u32,
        produced: Vec<Value>,
    ) -> Result<(), RunError> {
        if produced.len() != count {
            return Err(self.err(
                BOUNDS,
                format!("`{name}` needs {count} lanes, got {}", produced.len()),
                Some(name.to_string()),
                "the block must leave exactly the lane count",
            ));
        }
        let mut lanes = Vec::with_capacity(count);
        for x in produced {
            lanes.push(self.coerce_lane(name, x, is_float, signed, bits)?);
        }
        self.push(Value::Vec(VecVal {
            name,
            count,
            is_float,
            signed,
            bits,
            lanes,
        }));
        Ok(())
    }

    pub fn bad_arm_count(&self, n: usize) -> RunError {
        self.bad_pat(format!(
            "match arms are [pattern][body] pairs; got {n} blocks"
        ))
    }

    pub fn bad_arm_shape(&self) -> RunError {
        self.bad_pat("each arm is [pattern] [body], both blocks".into())
    }

    pub fn unmatched(&self, subject: &Value) -> RunError {
        let what = match subject {
            Value::Res(r) if !r.ok => "err result".to_string(),
            Value::Res(_) => "ok result".to_string(),
            other => format!("{} subject", other.type_name()),
        };
        let hint = if matches!(subject, Value::Res(_)) {
            "handle it: [err] [ ... ], or add a default arm [any] [ ... ]"
        } else {
            "add a default arm: [any] [ ... ]"
        };
        self.err(
            NO_MATCH,
            format!("no arm matched the {what}"),
            Some("??".into()),
            hint,
        )
    }

    /// Decide one native pattern block. `ops` is that block's instruction list.
    pub fn match_native(
        &mut self,
        subject: &Value,
        ops: &[NatOp],
        desc: &dyn Fn(u32) -> Vec<NatOp>,
    ) -> Result<Option<Value>, RunError> {
        let nodes = nodes_of(ops, desc);
        match self.pattern_matches(subject, &nodes)? {
            Some((value, binds)) => {
                for (name, val) in binds {
                    self.env.insert(name, val);
                }
                Ok(Some(value))
            }
            None => Ok(None),
        }
    }
}

fn nodes_of(ops: &[NatOp], desc: &dyn Fn(u32) -> Vec<NatOp>) -> Vec<Node> {
    ops.iter().map(|op| node_of(op, desc)).collect()
}

fn node_of(op: &NatOp, desc: &dyn Fn(u32) -> Vec<NatOp>) -> Node {
    let kind = if let NatOp::Block(id) = op {
        NodeKind::Blk(nodes_of(&desc(*id), desc))
    } else {
        return nat_node(op);
    };
    Node::new(kind, Pos::default())
}

fn nat_node(op: &NatOp) -> Node {
    let kind = match op {
        NatOp::Int(v) => NodeKind::Int(*v),
        NatOp::Float(v) => NodeKind::Float(*v),
        NatOp::Str(s) => NodeKind::Str(s.clone()),
        NatOp::Name(s) => NodeKind::Name(s.clone()),
        NatOp::Op(s) => NodeKind::Op(s.clone()),
        NatOp::Block(_) => NodeKind::Blk(Vec::new()),
        NatOp::Cap(s) => NodeKind::Cap(s.clone()),
        NatOp::Bind(s) => NodeKind::Bind(s.clone()),
        NatOp::Move(s) => NodeKind::Move(s.clone()),
    };
    Node::new(kind, Pos::default())
}
