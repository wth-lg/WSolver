/// Same rank, class, single-card and exact-hand search across Hold’em comparisons.
pub(in crate::desktop) struct HandQuery(String);

impl HandQuery {
    pub(in crate::desktop) fn new(input: &str) -> Self {
        let text: String = input
            .chars()
            .filter(|c| !c.is_whitespace() && !matches!(c, '\u{fe0e}' | '\u{fe0f}'))
            .map(|c| match c.to_ascii_lowercase() {
                '♣' => 'c',
                '♦' => 'd',
                '♥' => 'h',
                '♠' => 's',
                lower @ ('c' | 'd' | 'h' | 's' | 'o') => lower,
                _ => c.to_ascii_uppercase(),
            })
            .collect();
        Self(text.replace("10", "T"))
    }

    pub(in crate::desktop) fn matches(&self, name: &str) -> bool {
        let [r, s, t, u] = *name.as_bytes() else {
            return false;
        };
        let pair = |a: u8, b: u8| (a == r && b == t) || (a == t && b == r);
        match self.0.as_bytes() {
            [] => true,
            &[a] => a == r || a == t,
            &[a, b] => pair(a, b) || (a == r && b == s) || (a == t && b == u),
            &[a, b, suffix] => r != t && pair(a, b) && suffix == if s == u { b's' } else { b'o' },
            &[a, b, c, d] => [a, b, c, d] == [r, s, t, u] || [a, b, c, d] == [t, u, r, s],
            _ => false,
        }
    }
}
