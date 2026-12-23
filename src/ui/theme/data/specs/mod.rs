mod built_in;
mod community;

use super::ThemeSpec;

pub(super) fn theme_specs() -> impl Iterator<Item = &'static ThemeSpec> {
    built_in::THEME_SPECS_BUILT_IN
        .iter()
        .chain(community::THEME_SPECS_COMMUNITY.iter())
}
