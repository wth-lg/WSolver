//! Split a frozen seat pass into contiguous private hands. Only the
//! ordered root reduction and seat installation need other hands' results.
use super::{Deal, Update, Values};

const STACK: usize = 2 << 20;

pub(super) struct Workers {
    pool: Option<rayon::ThreadPool>,
    output: Vec<Values>,
}

impl Workers {
    // The game caps each range at 128 hands. Validate before multiplying
    // by the untrusted request, and skip the pool for a single useful lane.
    pub(super) fn budget(request: usize, hands: usize) -> Result<(usize, usize), String> {
        if !(1..=4).contains(&request) {
            return Err("use 1 to 4 three-seat workers".into());
        }
        let n = request.min(hands);
        let extra = if n > 1 {
            n * STACK + hands * size_of::<Values>()
        } else {
            0
        };
        Ok((n, extra))
    }

    pub(super) fn new(workers: usize, hands: usize) -> Result<Self, String> {
        let mut output = Vec::new();
        let pool = if workers > 1 {
            output
                .try_reserve_exact(hands)
                .map_err(|_| "cannot allocate three-seat hand values")?;
            output.resize(hands, Values::default());
            Some(
                rayon::ThreadPoolBuilder::new()
                    .num_threads(workers)
                    .stack_size(STACK)
                    .build()
                    .map_err(|e| format!("cannot start three-seat workers: {e}"))?,
            )
        } else {
            None
        };
        Ok(Self { pool, output })
    }

    pub(super) fn run(
        &mut self,
        hands: usize,
        scratch: &mut [Deal],
        mut update: Option<Update<'_>>,
        walk: impl Fn(usize, &mut [Deal], Option<Update<'_>>) -> Result<Values, String> + Sync,
    ) -> Result<Values, String> {
        let mut total = Values::default();
        let mut add = |v: Values| {
            total.policy += v.policy;
            total.best_response += v.best_response;
        };
        if let Some(pool) = &self.pool
            && hands > 1
        {
            let out = &mut self.output[..hands];
            let lanes = pool.current_num_threads().min(hands);
            pool.install(|| batch(&walk, 0, out, scratch, update, lanes))?;
            for &v in out.iter() {
                add(v);
            }
        } else {
            for hand in 0..hands {
                add(walk(hand, scratch, update.as_mut().map(|u| u.take(1)))?);
            }
        }
        Ok(total)
    }
}

fn batch(
    walk: &(impl Fn(usize, &mut [Deal], Option<Update<'_>>) -> Result<Values, String> + Sync),
    first: usize,
    out: &mut [Values],
    scratch: &mut [Deal],
    mut update: Option<Update<'_>>,
    lanes: usize,
) -> Result<(), String> {
    if lanes == 1 {
        for (i, v) in out.iter_mut().enumerate() {
            *v = walk(first + i, scratch, update.as_mut().map(|u| u.take(1)))?;
        }
        return Ok(());
    }
    let left = lanes / 2;
    let mid = out.len() * left / lanes;
    let (a, b) = out.split_at_mut(mid);
    let (sa, sb) = scratch.split_at_mut(scratch.len() / lanes * left);
    let ua = update.as_mut().map(|u| u.take(mid));
    let (x, y) = rayon::join(
        || batch(walk, first, a, sa, ua, left),
        || batch(walk, first + mid, b, sb, update, lanes - left),
    );
    // Both batches have joined. Prefer the first failing hand in input order.
    x.and(y)
}
