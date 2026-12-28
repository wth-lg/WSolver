use super::{Clock, CompactEstimate, Method, Mode, Preflight, Progress, ReportedOutcome, Trainer};
use crate::navigation::restrict::Projection;
use std::sync::atomic::AtomicBool;

impl Projection<'_> {
    fn prepare(self, mode: Mode, cancel: &AtomicBool) -> Result<(Preflight, Clock), String> {
        let (source, cuts) = self.input();
        if source.root_values {
            return Err("Turn off root_values or use native mode for per-hand root values.".into());
        }
        Trainer::prepare_with_cuts(source.clone(), cancel, mode, cuts)
    }

    pub(crate) fn quote(
        self,
        method: Method,
        mode: Mode,
        cancel: &AtomicBool,
    ) -> Result<CompactEstimate, String> {
        let (prepared, clock) = self.prepare(mode, cancel)?;
        let quote = prepared.estimate(method)?;
        clock.check(cancel)?;
        Ok(quote)
    }

    pub(crate) fn train(
        self,
        method: Method,
        mode: Mode,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<(CompactEstimate, ReportedOutcome), String> {
        let (prepared, clock) = self.prepare(mode, cancel)?;
        let quote = prepared.estimate(method)?;
        clock.check(cancel)?;
        // Include the predictor and both report buffers before building runouts or arrays.
        if !quote.fits_with_reports() {
            return Err(format!(
                "compact training with reports needs {} bytes, above max_memory_mb",
                quote.with_reports_bytes
            ));
        }
        let size = prepared.sizing(quote.threads);
        let trainer = Trainer::allocate(prepared, clock, size, Vec::new(), cancel)?;
        Ok((quote, trainer.run_with_reports(method, cancel, notify)?))
    }
}
