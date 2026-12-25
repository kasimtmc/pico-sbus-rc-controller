//! KompozR arayüzü. Bu aşamada yalnız "Pico RC" yazan boş bir yüzey; sayfalar sonra eklenir.

use kompoz::prelude::*;

/// Uygulamanın kök bileşeni.
#[kompozable]
pub fn App() {
    MaterialTheme(
        content = {
            Surface(
                modifier = Modifier.fill_max_size(),
                content = {
                    Box(
                        modifier = Modifier.fill_max_size(),
                        content_alignment = Alignment::Center,
                        content = {
                            Text(
                                "Pico RC",
                                style = MaterialTheme::typography().headline_medium,
                            );
                        },
                    );
                },
            );
        },
    );
}

#[cfg(test)]
mod tests {
    use kompoz::test::KompozTestRule;

    #[test]
    fn bos_yuzey_pico_rc_yazar() {
        let rule = KompozTestRule::new(super::App);
        rule.on_node_with_text("Pico RC").assert_exists();
    }
}
