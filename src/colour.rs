//! Damage depends on how close a tower's colour is to the creep's.

/// Channels of a `#rrggbb` colour, 0 to 1.
fn rgb(hex: &str) -> [f32; 3] {
    let n = u32::from_str_radix(&hex[1..], 16).unwrap_or(0);
    [n >> 16, n >> 8, n].map(|c| (c & 255) as f32 / 255.0)
}

/// Straight-line distance in RGB: 0 for the same colour, 1 for black to white.
pub fn distance(a: &str, b: &str) -> f32 {
    let (a, b) = (rgb(a), rgb(b));
    let sum: f32 = a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum();
    (sum / 3.0).sqrt()
}

/// `a` with a share `t` of `b` mixed in.
pub fn mix(a: &str, b: &str, t: f32) -> String {
    let (a, b) = (rgb(a), rgb(b));
    let c = |i: usize| ((a[i] + (b[i] - a[i]) * t) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", c(0), c(1), c(2))
}

/// Damage multiplier: 1.5 for a close match, falling to 0.5 for far colours.
pub fn match_mult(tower: &str, creep: &str) -> f32 {
    (1.65 - 2.0 * distance(tower, creep)).clamp(0.5, 1.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixing_goes_from_one_colour_to_the_other() {
        assert_eq!(mix("#102030", "#ffffff", 0.0), "#102030");
        assert_eq!(mix("#102030", "#ffffff", 1.0), "#ffffff");
        assert_eq!(mix("#000000", "#ffffff", 0.5), "#808080");
    }

    #[test]
    fn closer_colours_hit_harder() {
        assert_eq!(distance("#ff0000", "#ff0000"), 0.0);
        assert!((distance("#000000", "#ffffff") - 1.0).abs() < 1e-5);
        assert_eq!(match_mult("#d01530", "#d01530"), 1.5);
        assert_eq!(match_mult("#000000", "#ffffff"), 0.5);
        let red = |c| match_mult(c, "#e53935");
        assert!(red("#ee3130") > red("#ff8a75") && red("#ff8a75") > red("#1f6fe0"));
    }
}
