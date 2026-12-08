//! Zero-initializes SPIR-V variables (`Private` and `Function` storage) that can be read before
//! being written on any control-flow path, and replaces `OpUndef` of zeroable types with
//! `OpConstantNull` (ported from Vitrail's `LocalZeroes`).

use std::collections::{BTreeMap, HashMap};

const MAGIC: u32 = 0x0723_0203;
const HEADER_WORDS: usize = 5;

const OP_UNDEF: u32 = 1;
const OP_ENTRY_POINT: u32 = 15;
const OP_TYPE_FIRST: u32 = 19;
const OP_TYPE_LAST: u32 = 39;
const OP_TYPE_IMAGE: u32 = 25;
const OP_TYPE_SAMPLER: u32 = 26;
const OP_TYPE_SAMPLED_IMAGE: u32 = 27;
const OP_TYPE_ARRAY: u32 = 28;
const OP_TYPE_RUNTIME_ARRAY: u32 = 29;
const OP_TYPE_STRUCT: u32 = 30;
const OP_TYPE_OPAQUE: u32 = 31;
const OP_TYPE_POINTER: u32 = 32;
const OP_TYPE_FORWARD_POINTER: u32 = 39;
const OP_CONSTANT_NULL: u32 = 46;
const OP_FUNCTION: u32 = 54;
const OP_FUNCTION_PARAMETER: u32 = 55;
const OP_FUNCTION_END: u32 = 56;
const OP_FUNCTION_CALL: u32 = 57;
const OP_VARIABLE: u32 = 59;
const OP_LOAD: u32 = 61;
const OP_STORE: u32 = 62;
const OP_COPY_MEMORY: u32 = 63;
const OP_ACCESS_CHAIN: u32 = 65;
const OP_IN_BOUNDS_ACCESS_CHAIN: u32 = 66;
const OP_PTR_ACCESS_CHAIN: u32 = 67;
const OP_COPY_OBJECT: u32 = 83;
const OP_LABEL: u32 = 248;
const OP_BRANCH: u32 = 249;
const OP_BRANCH_CONDITIONAL: u32 = 250;
const OP_SWITCH: u32 = 251;
const OP_KILL: u32 = 252;
const OP_RETURN: u32 = 253;
const OP_RETURN_VALUE: u32 = 254;
const OP_UNREACHABLE: u32 = 255;
const OP_TERMINATE_INVOCATION: u32 = 4416;

const STORAGE_PRIVATE: u32 = 6;
const STORAGE_FUNCTION: u32 = 7;

const CONSTANT_NULL_HEAD: u32 = (3 << 16) | OP_CONSTANT_NULL;
const VARIABLE_WITH_INITIALISER_HEAD: u32 = (5 << 16) | OP_VARIABLE;
const MOST_ROUNDS: usize = 32;

/// Rewrites `words` in place when any potentially uninitialized variable or `OpUndef` is found.
pub(crate) fn apply(words: Vec<u32>) -> Vec<u32> {
    if !readable(&words) {
        return words;
    }
    let types = Types::read(&words);
    let mut entry_points = Vec::new();
    let mut private_ids = Vec::new();
    let mut private_at = Vec::new();
    let mut undef_at = BTreeMap::new();

    let mut at = HEADER_WORDS;
    while at < words.len() {
        let count = (words[at] >> 16) as usize;
        let opcode = words[at] & 0xFFFF;
        if opcode == OP_ENTRY_POINT && count >= 3 {
            entry_points.push(words[at + 2]);
        } else if opcode == OP_VARIABLE
            && count == 4
            && words[at + 3] == STORAGE_PRIVATE
            && types.zeroable_pointee(words[at + 1]).is_some()
        {
            private_ids.push(words[at + 2]);
            private_at.push(at);
        } else if opcode == OP_UNDEF && count == 3 && types.zeroable(words[at + 1]) {
            undef_at.insert(at, words[at + 1]);
        }
        at += count;
    }

    let mut functions = Vec::new();
    at = HEADER_WORDS;
    while at < words.len() {
        let count = (words[at] >> 16) as usize;
        if (words[at] & 0xFFFF) == OP_FUNCTION {
            let func = Function::read(&words, at, &types, &private_ids);
            at = func.end;
            functions.push(func);
            continue;
        }
        at += count;
    }

    let mut zero_at = BTreeMap::new();
    read_first(
        &words,
        &functions,
        &entry_points,
        &private_at,
        &types,
        &mut zero_at,
    );
    if zero_at.is_empty() && undef_at.is_empty() {
        return words;
    }

    let mut nulls: BTreeMap<u32, u32> = BTreeMap::new();
    let mut undefs_by_type: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut bound = words[3];
    for &pointee in zero_at.values() {
        if let std::collections::btree_map::Entry::Vacant(e) = nulls.entry(pointee) {
            e.insert(bound);
            bound += 1;
        }
    }
    for (&pos, &ty) in &undef_at {
        undefs_by_type.entry(ty).or_default().push(words[pos + 2]);
    }

    let mut out = Vec::with_capacity(words.len() + 3 * nulls.len() + zero_at.len());
    out.extend_from_slice(&words[..HEADER_WORDS]);
    out[3] = bound;

    at = HEADER_WORDS;
    while at < words.len() {
        let count = (words[at] >> 16) as usize;
        let opcode = words[at] & 0xFFFF;
        if let Some(&pointee) = zero_at.get(&at) {
            out.push(VARIABLE_WITH_INITIALISER_HEAD);
            out.push(words[at + 1]);
            out.push(words[at + 2]);
            out.push(words[at + 3]);
            out.push(nulls[&pointee]);
            at += count;
            continue;
        }
        if undef_at.contains_key(&at) {
            at += count;
            continue;
        }
        out.extend_from_slice(&words[at..at + count]);
        if (OP_TYPE_FIRST..=OP_TYPE_LAST).contains(&opcode)
            && opcode != OP_TYPE_FORWARD_POINTER
            && count >= 2
        {
            let ty = words[at + 1];
            if let Some(&zero) = nulls.get(&ty) {
                out.push(CONSTANT_NULL_HEAD);
                out.push(ty);
                out.push(zero);
            }
            if let Some(ids) = undefs_by_type.get(&ty) {
                for &id in ids {
                    out.push(CONSTANT_NULL_HEAD);
                    out.push(ty);
                    out.push(id);
                }
            }
        }
        at += count;
    }
    out
}

fn readable(words: &[u32]) -> bool {
    if words.len() < HEADER_WORDS || words[0] != MAGIC {
        return false;
    }
    let mut at = HEADER_WORDS;
    while at < words.len() {
        let count = (words[at] >> 16) as usize;
        if count == 0 || at + count > words.len() {
            return false;
        }
        at += count;
    }
    true
}

struct Types {
    opcodes: HashMap<u32, u32>,
    members: HashMap<u32, Vec<u32>>,
    pointees: HashMap<u32, u32>,
}

impl Types {
    fn read(words: &[u32]) -> Self {
        let mut opcodes = HashMap::new();
        let mut members = HashMap::new();
        let mut pointees = HashMap::new();
        let mut at = HEADER_WORDS;
        while at < words.len() {
            let count = (words[at] >> 16) as usize;
            let opcode = words[at] & 0xFFFF;
            if (OP_TYPE_FIRST..=OP_TYPE_LAST).contains(&opcode)
                && opcode != OP_TYPE_FORWARD_POINTER
                && count >= 2
            {
                let id = words[at + 1];
                opcodes.insert(id, opcode);
                if opcode == OP_TYPE_POINTER && count >= 4 {
                    pointees.insert(id, words[at + 3]);
                } else if opcode == OP_TYPE_ARRAY && count >= 3 {
                    members.insert(id, vec![words[at + 2]]);
                } else if opcode == OP_TYPE_STRUCT {
                    members.insert(id, words[at + 2..at + count].to_vec());
                }
            }
            at += count;
        }
        Self {
            opcodes,
            members,
            pointees,
        }
    }

    fn zeroable_pointee(&self, pointer_ty: u32) -> Option<u32> {
        let pointee = *self.pointees.get(&pointer_ty)?;
        self.zeroable(pointee).then_some(pointee)
    }

    fn zeroable(&self, ty: u32) -> bool {
        let Some(&opcode) = self.opcodes.get(&ty) else {
            return false;
        };
        if matches!(
            opcode,
            OP_TYPE_IMAGE
                | OP_TYPE_SAMPLER
                | OP_TYPE_SAMPLED_IMAGE
                | OP_TYPE_RUNTIME_ARRAY
                | OP_TYPE_OPAQUE
                | OP_TYPE_POINTER
        ) {
            return false;
        }
        self.members
            .get(&ty)
            .is_none_or(|list| list.iter().all(|&m| self.zeroable(m)))
    }
}

#[derive(Clone)]
struct BitSet {
    words: Vec<u64>,
    len: usize,
}

impl BitSet {
    fn new(len: usize) -> Self {
        Self {
            words: vec![0; len.div_ceil(64)],
            len,
        }
    }

    fn set_all(&mut self, value: bool) {
        self.words.fill(if value { u64::MAX } else { 0 });
        if value && !self.words.is_empty() {
            let rem = self.len % 64;
            if rem != 0 {
                let last = self.words.len() - 1;
                self.words[last] &= (1u64 << rem) - 1;
            }
        }
    }

    fn get(&self, idx: usize) -> bool {
        idx < self.len && ((self.words[idx / 64] >> (idx % 64)) & 1) != 0
    }

    fn set(&mut self, idx: usize) {
        if idx < self.len {
            self.words[idx / 64] |= 1u64 << (idx % 64);
        }
    }

    fn and_with(&mut self, other: &Self) {
        for (a, b) in self.words.iter_mut().zip(&other.words) {
            *a &= *b;
        }
    }

    fn prefix_bits(&self, count: usize) -> Self {
        let mut out = Self::new(count);
        for i in 0..count {
            if self.get(i) {
                out.set(i);
            }
        }
        out
    }

    fn eq_bits(&self, other: &Self) -> bool {
        self.words == other.words
    }
}

struct Block {
    start: usize,
    end: usize,
    successors: Vec<u32>,
    returns: bool,
}

#[derive(Clone)]
struct Summary {
    reads_first: BitSet,
    defines: BitSet,
}

impl Summary {
    fn unknown(shared: usize) -> Self {
        let mut reads_first = BitSet::new(shared);
        reads_first.set_all(true);
        Self {
            reads_first,
            defines: BitSet::new(shared),
        }
    }

    fn same(&self, other: &Self) -> bool {
        self.reads_first.eq_bits(&other.reads_first) && self.defines.eq_bits(&other.defines)
    }
}

struct Function {
    id: u32,
    end: usize,
    parameters: usize,
    shared: usize,
    blocks: Vec<Block>,
    label_to_block: HashMap<u32, usize>,
    index: HashMap<u32, usize>,
    local_at: Vec<usize>,
    aliases: HashMap<u32, usize>,
}

impl Function {
    fn read(words: &[u32], start: usize, types: &Types, private_ids: &[u32]) -> Self {
        let id = words[start + 2];
        let mut blocks = Vec::new();
        let mut label_to_block = HashMap::new();
        let mut index = HashMap::new();
        let mut local_at = Vec::new();
        let mut aliases = HashMap::new();
        let mut parameters = 0;

        let mut at = start + (words[start] >> 16) as usize;
        while at < words.len() && (words[at] & 0xFFFF) == OP_FUNCTION_PARAMETER {
            if types.zeroable_pointee(words[at + 1]).is_some() {
                index.insert(words[at + 2], parameters);
            }
            parameters += 1;
            at += (words[at] >> 16) as usize;
        }
        for (k, &priv_id) in private_ids.iter().enumerate() {
            index.insert(priv_id, parameters + k);
        }
        let shared = parameters + private_ids.len();
        let mut block_start = None;

        while at < words.len() {
            let count = (words[at] >> 16) as usize;
            let opcode = words[at] & 0xFFFF;
            if opcode == OP_FUNCTION_END {
                at += count;
                break;
            }
            if opcode == OP_LABEL {
                block_start = Some(at);
                label_to_block.insert(words[at + 1], blocks.len());
            } else if opcode == OP_VARIABLE && count == 4 && words[at + 3] == STORAGE_FUNCTION {
                if types.zeroable_pointee(words[at + 1]).is_some() {
                    index.insert(words[at + 2], shared + local_at.len());
                    local_at.push(at);
                }
            } else if matches!(
                opcode,
                OP_ACCESS_CHAIN | OP_IN_BOUNDS_ACCESS_CHAIN | OP_PTR_ACCESS_CHAIN | OP_COPY_OBJECT
            ) {
                if let Some(base_idx) = lookup_base(words[at + 3], &index, &aliases) {
                    aliases.insert(words[at + 2], base_idx);
                }
            } else if is_terminator(opcode)
                && let Some(bs) = block_start.take()
            {
                blocks.push(Block {
                    start: bs,
                    end: at + count,
                    successors: successors(words, at),
                    returns: opcode == OP_RETURN || opcode == OP_RETURN_VALUE,
                });
            }
            at += count;
        }

        Self {
            id,
            end: at,
            parameters,
            shared,
            blocks,
            label_to_block,
            index,
            local_at,
            aliases,
        }
    }

    fn tracked(&self) -> usize {
        self.shared + self.local_at.len()
    }
}

fn read_first(
    words: &[u32],
    functions: &[Function],
    entry_points: &[u32],
    private_at: &[usize],
    types: &Types,
    zero_at: &mut BTreeMap<usize, u32>,
) {
    let by_id: HashMap<u32, &Function> = functions.iter().map(|f| (f.id, f)).collect();
    let mut summaries: HashMap<u32, Summary> = functions
        .iter()
        .map(|f| (f.id, Summary::unknown(f.shared)))
        .collect();
    let mut needs: HashMap<u32, BitSet> = HashMap::new();

    for _ in 0..MOST_ROUNDS {
        let mut moved = false;
        for func in functions {
            let mut read = BitSet::new(func.tracked());
            let summary = walk(words, func, &by_id, &summaries, &mut read);
            needs.insert(func.id, read);
            if !summary.same(&summaries[&func.id]) {
                summaries.insert(func.id, summary);
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }

    for func in functions {
        let Some(read) = needs.get(&func.id) else {
            continue;
        };
        let is_entry = entry_points.contains(&func.id);
        for idx in 0..func.tracked() {
            if !read.get(idx) {
                continue;
            }
            let pos = if idx >= func.shared {
                func.local_at[idx - func.shared]
            } else if is_entry && idx >= func.parameters {
                private_at[idx - func.parameters]
            } else {
                continue;
            };
            if let Some(pointee) = types.zeroable_pointee(words[pos + 1]) {
                zero_at.insert(pos, pointee);
            }
        }
    }
}

fn walk(
    words: &[u32],
    func: &Function,
    by_id: &HashMap<u32, &Function>,
    summaries: &HashMap<u32, Summary>,
    read: &mut BitSet,
) -> Summary {
    let tracked = func.tracked();
    if func.blocks.is_empty() {
        return Summary::unknown(func.shared);
    }
    let mut preds = vec![Vec::new(); func.blocks.len()];
    for (idx, block) in func.blocks.iter().enumerate() {
        for &label in &block.successors {
            if let Some(&target) = func.label_to_block.get(&label) {
                preds[target].push(idx);
            }
        }
    }

    let mut ins = Vec::with_capacity(func.blocks.len());
    let mut outs = Vec::with_capacity(func.blocks.len());
    for idx in 0..func.blocks.len() {
        let mut in_bits = BitSet::new(tracked);
        if idx > 0 {
            in_bits.set_all(true);
        }
        let out_bits = transfer(
            words,
            func,
            &func.blocks[idx],
            &in_bits,
            by_id,
            summaries,
            None,
        );
        ins.push(in_bits);
        outs.push(out_bits);
    }

    loop {
        let mut moved = false;
        for idx in 1..func.blocks.len() {
            if preds[idx].is_empty() {
                continue;
            }
            let mut meet = BitSet::new(tracked);
            meet.set_all(true);
            for &pred in &preds[idx] {
                meet.and_with(&outs[pred]);
            }
            if !meet.eq_bits(&ins[idx]) {
                outs[idx] = transfer(
                    words,
                    func,
                    &func.blocks[idx],
                    &meet,
                    by_id,
                    summaries,
                    None,
                );
                ins[idx] = meet;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }

    let mut defined = BitSet::new(tracked);
    defined.set_all(true);
    for (idx, block) in func.blocks.iter().enumerate() {
        let out = transfer(words, func, block, &ins[idx], by_id, summaries, Some(read));
        if block.returns {
            defined.and_with(&out);
        }
    }
    Summary {
        reads_first: read.prefix_bits(func.shared),
        defines: defined.prefix_bits(func.shared),
    }
}

fn transfer(
    words: &[u32],
    func: &Function,
    block: &Block,
    in_bits: &BitSet,
    by_id: &HashMap<u32, &Function>,
    summaries: &HashMap<u32, Summary>,
    mut read: Option<&mut BitSet>,
) -> BitSet {
    let mut defined = in_bits.clone();
    let mut at = block.start;
    while at < block.end {
        let count = (words[at] >> 16) as usize;
        let opcode = words[at] & 0xFFFF;
        match opcode {
            OP_STORE => define(words[at + 1], &mut defined, &func.index),
            OP_LOAD => mark_use(
                words[at + 3],
                &defined,
                &func.index,
                &func.aliases,
                read.as_deref_mut(),
            ),
            OP_COPY_MEMORY => {
                mark_use(
                    words[at + 2],
                    &defined,
                    &func.index,
                    &func.aliases,
                    read.as_deref_mut(),
                );
                define(words[at + 1], &mut defined, &func.index);
            }
            OP_FUNCTION_CALL => call(
                words,
                at,
                func,
                by_id,
                summaries,
                &mut defined,
                read.as_deref_mut(),
            ),
            _ => {}
        }
        at += count;
    }
    defined
}

fn call(
    words: &[u32],
    at: usize,
    caller: &Function,
    by_id: &HashMap<u32, &Function>,
    summaries: &HashMap<u32, Summary>,
    defined: &mut BitSet,
    mut read: Option<&mut BitSet>,
) {
    let count = (words[at] >> 16) as usize;
    let callee_id = words[at + 3];
    let callee = by_id.get(&callee_id).copied();
    let summary = summaries.get(&callee_id);
    for arg in 0..(count.saturating_sub(4)) {
        let pointer = words[at + 4 + arg];
        if summary.is_none_or(|s| s.reads_first.get(arg)) {
            mark_use(
                pointer,
                defined,
                &caller.index,
                &caller.aliases,
                read.as_deref_mut(),
            );
        }
        if summary.is_some_and(|s| s.defines.get(arg)) {
            define(pointer, defined, &caller.index);
        }
    }
    let (Some(callee), Some(summary)) = (callee, summary) else {
        for k in caller.parameters..caller.shared {
            if !defined.get(k)
                && let Some(r) = read.as_deref_mut()
            {
                r.set(k);
            }
        }
        return;
    };
    let globals = caller.shared - caller.parameters;
    for k in 0..globals {
        let here = caller.parameters + k;
        let there = callee.parameters + k;
        if summary.reads_first.get(there)
            && !defined.get(here)
            && let Some(r) = read.as_deref_mut()
        {
            r.set(here);
        }
        if summary.defines.get(there) {
            defined.set(here);
        }
    }
}

fn define(pointer: u32, defined: &mut BitSet, index: &HashMap<u32, usize>) {
    if let Some(&whole) = index.get(&pointer) {
        defined.set(whole);
    }
}

fn mark_use(
    pointer: u32,
    defined: &BitSet,
    index: &HashMap<u32, usize>,
    aliases: &HashMap<u32, usize>,
    read: Option<&mut BitSet>,
) {
    if let Some(base) = lookup_base(pointer, index, aliases)
        && !defined.get(base)
        && let Some(r) = read
    {
        r.set(base);
    }
}

fn lookup_base(
    pointer: u32,
    index: &HashMap<u32, usize>,
    aliases: &HashMap<u32, usize>,
) -> Option<usize> {
    index
        .get(&pointer)
        .or_else(|| aliases.get(&pointer))
        .copied()
}

fn is_terminator(opcode: u32) -> bool {
    matches!(
        opcode,
        OP_BRANCH
            | OP_BRANCH_CONDITIONAL
            | OP_SWITCH
            | OP_KILL
            | OP_RETURN
            | OP_RETURN_VALUE
            | OP_UNREACHABLE
            | OP_TERMINATE_INVOCATION
    )
}

fn successors(words: &[u32], at: usize) -> Vec<u32> {
    let count = (words[at] >> 16) as usize;
    let opcode = words[at] & 0xFFFF;
    let mut targets = Vec::new();
    if opcode == OP_BRANCH && count >= 2 {
        targets.push(words[at + 1]);
    } else if opcode == OP_BRANCH_CONDITIONAL && count >= 4 {
        targets.push(words[at + 2]);
        targets.push(words[at + 3]);
    } else if opcode == OP_SWITCH && count >= 3 {
        targets.push(words[at + 2]);
        let mut label = at + 4;
        while label < at + count {
            targets.push(words[label]);
            label += 2;
        }
    }
    targets
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(opcode: u32, args: &[u32]) -> Vec<u32> {
        let mut out = vec![(((args.len() + 1) as u32) << 16) | opcode];
        out.extend_from_slice(args);
        out
    }

    #[test]
    fn zeroes_uninitialized_read_first_local_and_undef() {
        // Minimal SPIR-V module: f32 (1), *Function f32 (2), void (3), fn() (4), fn_id (5),
        // label (6), var_read_first (7), var_written_first (8), val (9), const_1 (10), undef (11)
        let mut words = vec![MAGIC, 0x0001_0300, 0, 12, 0];
        words.extend(op(22, &[1, 32])); // OpTypeFloat %1 32
        words.extend(op(32, &[2, STORAGE_FUNCTION, 1])); // OpTypePointer %2 Function %1
        words.extend(op(19, &[3])); // OpTypeVoid %3
        words.extend(op(33, &[4, 3])); // OpTypeFunction %4 %3
        words.extend(op(1, &[1, 11])); // OpUndef %1 %11
        words.extend(op(54, &[3, 5, 0, 4])); // OpFunction %3 %5 0 %4
        words.extend(op(248, &[6])); // OpLabel %6
        words.extend(op(59, &[2, 7, STORAGE_FUNCTION])); // OpVariable %2 %7 Function
        words.extend(op(59, &[2, 8, STORAGE_FUNCTION])); // OpVariable %2 %8 Function
        words.extend(op(61, &[1, 9, 7])); // OpLoad %1 %9 %7 (read before write!)
        words.extend(op(62, &[8, 9])); // OpStore %8 %9 (written before read!)
        words.extend(op(253, &[])); // OpReturn
        words.extend(op(56, &[])); // OpFunctionEnd

        let out = apply(words);
        assert!(
            out.windows(2)
                .any(|w| w[0] == CONSTANT_NULL_HEAD && w[1] == 1)
        );
        assert!(out.contains(&VARIABLE_WITH_INITIALISER_HEAD));
        // Only one OpVariable should get an initializer (%7), %8 stays 4-word uninitialized.
        let init_vars = out
            .iter()
            .filter(|&&w| w == VARIABLE_WITH_INITIALISER_HEAD)
            .count();
        assert_eq!(init_vars, 1);
    }
}
