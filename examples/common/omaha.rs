use wsolver::equity::omaha::postflop::{Method, Predictive, Schedule};

pub fn rules() -> [(&'static str, Method); 9] {
    use Predictive::*;
    use Schedule::*;
    [
        ("Stock", Stock.into()),
        ("HS-15", Hs15.into()),
        ("HS-30", Hs30.into()),
        ("CFR+", CfrPlus.into()),
        ("DCFR+", DcfrPlus.into()),
        ("DCFR", Dcfr.into()),
        ("PCFR+", PcfrPlus.into()),
        ("PDCFR+", PdcfrPlus.into()),
        ("Half", Half.into()),
    ]
}
