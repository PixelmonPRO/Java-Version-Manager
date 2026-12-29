use super::{Installation, Palette, style::row};
use gpui_kit::{Div, ParentElement, Styled, px, rgb};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Vendor {
    Temurin,
    Zulu,
    Corretto,
    Liberica,
    GraalVm,
    GraalVmCe,
    Oracle,
    Microsoft,
    JetBrains,
    ProJava,
    OpenJdk,
    Unknown,
}

impl Vendor {
    pub(super) fn installed(item: &Installation) -> Self {
        Self::detect(
            item.provider.as_deref(),
            item.vendor.as_deref(),
            item.home
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default(),
        )
    }

    fn detect(provider: Option<&str>, vendor: Option<&str>, folder: &str) -> Self {
        let source = [provider, vendor]
            .into_iter()
            .flatten()
            .map(Self::named)
            .find(|v| *v != Self::Unknown)
            .unwrap_or(Self::Unknown);
        // Some legacy GraalVM CE folders carry the generic Oracle GraalVM provider.
        if matches!(
            source,
            Self::Unknown | Self::Oracle | Self::GraalVm | Self::OpenJdk
        ) {
            let name = folder.to_ascii_lowercase();
            if name.starts_with("graalvm-ce-") || name.starts_with("graalvm-community-") {
                return Self::GraalVmCe;
            }
            if name.starts_with("graalvm-") {
                return Self::GraalVm;
            }
            if source == Self::Unknown {
                if name.starts_with("pro-jre-") || name.starts_with("pro-jdk-") {
                    return Self::ProJava;
                }
                if name.starts_with("zulu")
                    && name.as_bytes().get(4).is_some_and(u8::is_ascii_digit)
                {
                    return Self::Zulu;
                }
                return Self::named(&name);
            }
        }
        source
    }

    pub(super) fn named(name: &str) -> Self {
        let name = name.trim().to_ascii_lowercase();
        let starts = |prefix: &str| {
            name.strip_prefix(prefix)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '-', '.', '_', ',']))
        };
        if starts("graalvm-ce")
            || starts("graalvm ce")
            || starts("graalvm community")
            || starts("graalvm-community")
        {
            Self::GraalVmCe
        } else if starts("graalvm") || starts("oracle graalvm") {
            Self::GraalVm
        } else if starts("temurin")
            || starts("eclipse temurin")
            || starts("eclipse adoptium")
            || starts("adoptium")
            || starts("adoptopenjdk")
        {
            Self::Temurin
        } else if starts("azul") || starts("zulu") {
            Self::Zulu
        } else if starts("amazon") || starts("corretto") {
            Self::Corretto
        } else if starts("bellsoft") || starts("liberica") {
            Self::Liberica
        } else if starts("oracle") {
            Self::Oracle
        } else if starts("microsoft") {
            Self::Microsoft
        } else if starts("jetbrains") || starts("jbr") {
            Self::JetBrains
        } else if starts("pro-java") {
            Self::ProJava
        } else if starts("openjdk") {
            Self::OpenJdk
        } else {
            Self::Unknown
        }
    }

    pub(super) fn badge(self, p: Palette, size: f32) -> Div {
        let (icon, dark_ink, dark_fill, light_ink, light_fill) = match self {
            Self::Temurin => ("eclipse", 0xc6_b3_ff, 0x40_35_5c, 0x62_40_a0, 0xee_e8_ff),
            Self::Zulu => (
                "waves-horizontal",
                0x86_cc_ff,
                0x20_3f_5b,
                0x12_63_9c,
                0xdf_f1_ff,
            ),
            Self::Corretto => ("cloud", 0xff_bd_76, 0x53_3b_29, 0x93_46_06, 0xff_ed_d8),
            Self::Liberica => ("leaf", 0xb0_df_8c, 0x30_47_31, 0x35_6a_1e, 0xe6_f5_da),
            Self::GraalVm => ("gem", 0xff_9f_92, 0x55_36_39, 0xa6_38_30, 0xff_e6_df),
            Self::GraalVmCe => ("network", 0x83_e1_ed, 0x20_46_4e, 0x00_68_79, 0xdb_f5_fa),
            Self::Oracle => ("database", 0xff_9a_a6, 0x56_2f_39, 0xa5_2b_41, 0xff_e3_e8),
            Self::Microsoft => (
                "panels-top-left",
                0x9a_ae_ff,
                0x30_3d_60,
                0x38_4f_a1,
                0xe5_ea_ff,
            ),
            Self::JetBrains => ("rocket", 0xf5_a6_ea, 0x51_35_50, 0x90_27_81, 0xfa_e3_f6),
            Self::ProJava => ("zap", 0x7d_e4_c7, 0x1b_49_42, 0x00_69_52, 0xd8_f5_ea),
            Self::OpenJdk => ("box", 0xf4_d5_80, 0x4b_40_27, 0x80_58_00, 0xff_f2_cb),
            Self::Unknown => ("coffee", p.muted, p.line, p.muted, p.hover),
        };
        let (ink, fill) = if p.dark {
            (dark_ink, dark_fill)
        } else {
            (light_ink, light_fill)
        };
        row()
            .size(px(size))
            .flex_shrink_0()
            .justify_center()
            .rounded(px(size * 0.22))
            .bg(rgb(fill))
            .child(
                p.icon(icon)
                    .size(px((size * 0.72).round()))
                    .text_color(rgb(ink)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::Vendor::*;

    #[test]
    fn catalog_and_legacy_metadata_share_marks() {
        let mut expected = std::collections::BTreeMap::from([
            ("temurin", Temurin),
            ("zulu", Zulu),
            ("corretto", Corretto),
            ("liberica", Liberica),
            ("graalvm", GraalVm),
            ("graalvm-ce", GraalVmCe),
        ]);
        for (label, id) in crate::ui::settings::SUPPLIERS {
            let mark = expected.remove(id);
            assert_eq!(Some(super::Vendor::named(id)), mark, "supplier id {id}");
            assert_eq!(
                Some(super::Vendor::named(label)),
                mark,
                "display name {label}"
            );
        }
        assert!(expected.is_empty(), "Missing suppliers: {expected:?}");
        for (name, expected) in [
            ("Eclipse Adoptium (Temurin)", Temurin),
            ("Azul Systems, Inc.", Zulu),
            ("Amazon.com Inc.", Corretto),
            ("BellSoft", Liberica),
            ("GraalVM Community (Legacy)", GraalVmCe),
            ("Oracle Corporation", Oracle),
            ("Microsoft", Microsoft),
            ("JetBrains s.r.o.", JetBrains),
            ("PRO-Java · JDK", ProJava),
            ("OpenJDK", OpenJdk),
            ("Other OpenJDK", Unknown),
        ] {
            assert_eq!(super::Vendor::named(name), expected, "{name}");
        }
    }

    #[test]
    fn specific_distribution_resolves_ambiguous_release_files() {
        let detect = super::Vendor::detect;
        let provider = Some("Oracle GraalVM (for JDK 17+)");
        assert_eq!(detect(provider, Some("Oracle Corporation"), "jdk"), GraalVm);
        assert_eq!(detect(provider, None, "graalvm-ce-java8-21.3.1"), GraalVmCe);
        assert_eq!(detect(None, None, "PRO-JRE-25.0.5.1"), ProJava);
        assert_eq!(
            detect(Some("local"), Some("Azul Systems, Inc."), "jdk"),
            Zulu
        );
        assert_eq!(
            detect(None, Some("Microsoft"), "PRO-JRE-25.0.5.1"),
            Microsoft
        );
        assert_eq!(detect(None, None, "jdk-21"), Unknown);
    }
}
