use std::any::TypeId;
use std::sync::Arc;

use fs::Fs;
use gpui::{App, BorrowAppContext, Subscription};
use settings::{Settings, SettingsStore, update_settings_file};

use crate::{FeatureFlag, FeatureFlagValue, FeatureFlagsSettings};

pub struct FeatureFlagDescriptor {
    pub name: &'static str,
    pub variants: fn() -> Vec<FeatureFlagVariant>,
    pub on_variant_key: fn() -> &'static str,
    pub default_variant_key: fn() -> &'static str,
    pub enabled_for_all: fn() -> bool,
    pub enabled_in_dev_builds: fn() -> bool,
    pub type_id: fn() -> TypeId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeatureFlagVariant {
    pub override_key: &'static str,
    pub label: &'static str,
}

inventory::collect!(FeatureFlagDescriptor);

#[doc(hidden)]
pub mod __private {
    pub use inventory;
}

/// Submits a [`FeatureFlagDescriptor`] for this flag so it shows up in the
/// configuration UI and in `FeatureFlagStore::known_flags()`.
#[macro_export]
macro_rules! register_feature_flag {
    ($flag:ty) => {
        $crate::__private::inventory::submit! {
            $crate::FeatureFlagDescriptor {
                name: <$flag as $crate::FeatureFlag>::NAME,
                variants: || {
                    <<$flag as $crate::FeatureFlag>::Value as $crate::FeatureFlagValue>::all_variants()
                        .iter()
                        .map(|v| $crate::FeatureFlagVariant {
                            override_key: <<$flag as $crate::FeatureFlag>::Value as $crate::FeatureFlagValue>::override_key(v),
                            label: <<$flag as $crate::FeatureFlag>::Value as $crate::FeatureFlagValue>::label(v),
                        })
                        .collect()
                },
                on_variant_key: || {
                    <<$flag as $crate::FeatureFlag>::Value as $crate::FeatureFlagValue>::override_key(
                        &<<$flag as $crate::FeatureFlag>::Value as $crate::FeatureFlagValue>::on_variant(),
                    )
                },
                default_variant_key: || {
                    <<$flag as $crate::FeatureFlag>::Value as $crate::FeatureFlagValue>::override_key(
                        &<<$flag as $crate::FeatureFlag>::Value as ::std::default::Default>::default(),
                    )
                },
                enabled_for_all: <$flag as $crate::FeatureFlag>::enabled_for_all,
                enabled_in_dev_builds: <$flag as $crate::FeatureFlag>::enabled_in_dev_builds,
                type_id: || std::any::TypeId::of::<$flag>(),
            }
        }
    };
}

#[derive(Default)]
pub struct FeatureFlagStore {
    _settings_subscription: Option<Subscription>,
}

impl FeatureFlagStore {
    pub fn init(cx: &mut App) {
        let subscription = cx.observe_global::<SettingsStore>(|cx| {
            // Touch the global so anything observing `FeatureFlagStore` re-runs
            cx.update_default_global::<FeatureFlagStore, _>(|_, _| {});
        });

        cx.update_default_global::<FeatureFlagStore, _>(|store, _| {
            store._settings_subscription = Some(subscription);
        });
    }

    pub fn known_flags() -> impl Iterator<Item = &'static FeatureFlagDescriptor> {
        let mut seen = collections::HashSet::default();
        inventory::iter::<FeatureFlagDescriptor>().filter(move |d| seen.insert((d.type_id)()))
    }

    /// The user's override key for this flag, read directly from
    /// [`FeatureFlagsSettings`].
    pub fn override_for<'a>(flag_name: &str, cx: &'a App) -> Option<&'a str> {
        FeatureFlagsSettings::get_global(cx)
            .overrides
            .get(flag_name)
            .map(String::as_str)
    }

    /// Applies an override by writing to `settings.json`. The store's own
    /// `overrides` field will be updated when the settings-store observer
    /// fires. Pass the [`FeatureFlagValue::override_key`] of the variant
    /// you want forced.
    pub fn set_override(flag_name: &str, override_key: String, fs: Arc<dyn Fs>, cx: &App) {
        let flag_name = flag_name.to_owned();
        update_settings_file(fs, cx, move |content, _| {
            content
                .feature_flags
                .get_or_insert_default()
                .insert(flag_name, override_key);
        });
    }

    /// Removes any override for the given flag from `settings.json`. Leaves
    /// an empty `"feature_flags"` object rather than removing the key
    /// entirely so the user can see it's still a meaningful settings surface.
    pub fn clear_override(flag_name: &str, fs: Arc<dyn Fs>, cx: &App) {
        let flag_name = flag_name.to_owned();
        update_settings_file(fs, cx, move |content, _| {
            if let Some(map) = content.feature_flags.as_mut() {
                map.remove(&flag_name);
            }
        });
    }

    /// The resolved value of the flag: `enabled_for_all` first, then the
    /// override in [`FeatureFlagsSettings`], then the dev build default.
    pub fn try_flag_value<T: FeatureFlag>(&self, cx: &App) -> Option<T::Value> {
        if T::enabled_for_all() {
            return Some(T::Value::on_variant());
        }

        if let Some(override_key) = Self::override_for(T::NAME, cx) {
            return variant_from_key::<T::Value>(override_key);
        }

        if cfg!(debug_assertions) && T::enabled_in_dev_builds() {
            return Some(T::Value::on_variant());
        }

        None
    }

    /// Whether the flag resolves to its "on" value. Best for presence-style
    /// flags. For enum flags with meaningful non-default variants, prefer
    /// [`crate::FeatureFlagAppExt::flag_value`].
    pub fn has_flag<T: FeatureFlag>(&self, cx: &App) -> bool {
        self.try_flag_value::<T>(cx)
            .is_some_and(|v| v == T::Value::on_variant())
    }

    /// Mirrors the resolution order of [`Self::try_flag_value`], but falls
    /// back to the [`Default`] variant when no rule applies so the UI always
    /// shows *something* selected — matching what
    /// [`crate::FeatureFlagAppExt::flag_value`] would return.
    pub fn resolved_key(&self, descriptor: &FeatureFlagDescriptor, cx: &App) -> &'static str {
        let on_variant_key = (descriptor.on_variant_key)();

        if (descriptor.enabled_for_all)() {
            return on_variant_key;
        }

        if let Some(requested) = Self::override_for(descriptor.name, cx)
            && let Some(variant) = (descriptor.variants)()
                .into_iter()
                .find(|variant| variant.override_key == requested)
        {
            return variant.override_key;
        }

        if cfg!(debug_assertions) && (descriptor.enabled_in_dev_builds)() {
            return on_variant_key;
        }

        (descriptor.default_variant_key)()
    }

    /// Whether this flag is forced on by `enabled_for_all` and therefore not
    /// user-overridable. The UI uses this to render the row as disabled.
    pub fn is_forced_on(descriptor: &FeatureFlagDescriptor) -> bool {
        (descriptor.enabled_for_all)()
    }

    /// Fallback used when the store isn't installed as a global yet (e.g. very
    /// early in startup). Matches the pre-existing default behavior.
    pub fn has_flag_default<T: FeatureFlag>() -> bool {
        if T::enabled_for_all() {
            return true;
        }
        cfg!(debug_assertions) && T::enabled_in_dev_builds()
    }
}

fn variant_from_key<V: FeatureFlagValue>(key: &str) -> Option<V> {
    V::all_variants()
        .iter()
        .find(|v| v.override_key() == key)
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EnumFeatureFlag, FeatureFlag, PresenceFlag};
    use gpui::UpdateGlobal;
    use settings::SettingsStore;

    struct DemoFlag;
    impl FeatureFlag for DemoFlag {
        const NAME: &'static str = "demo";
        type Value = PresenceFlag;
        fn enabled_in_dev_builds() -> bool {
            false
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq, Debug, EnumFeatureFlag)]
    enum Intensity {
        #[default]
        Low,
        High,
    }

    struct IntensityFlag;
    impl FeatureFlag for IntensityFlag {
        const NAME: &'static str = "intensity";
        type Value = Intensity;
        fn enabled_for_all() -> bool {
            true
        }
    }

    fn init_settings_store(cx: &mut App) {
        let store = SettingsStore::test(cx);
        cx.set_global(store);
        SettingsStore::update_global(cx, |store, _| {
            store.register_setting::<FeatureFlagsSettings>();
        });
    }

    fn set_override(name: &str, value: &str, cx: &mut App) {
        SettingsStore::update_global(cx, |store: &mut SettingsStore, cx| {
            store.update_user_settings(cx, |content| {
                content
                    .feature_flags
                    .get_or_insert_default()
                    .insert(name.to_string(), value.to_string());
            });
        });
    }

    #[gpui::test]
    fn enabled_for_all_wins_over_override(cx: &mut App) {
        init_settings_store(cx);
        let store = FeatureFlagStore::default();
        set_override(IntensityFlag::NAME, "high", cx);
        assert_eq!(
            store.try_flag_value::<IntensityFlag>(cx),
            Some(Intensity::Low)
        );
    }

    #[gpui::test]
    fn enum_override_selects_specific_variant(cx: &mut App) {
        init_settings_store(cx);
        let store = FeatureFlagStore::default();
        // Dev builds would normally resolve to `Low`; the override pushes
        // us to `High` instead.
        set_override("enum-demo", "high", cx);

        struct EnumDemo;
        impl FeatureFlag for EnumDemo {
            const NAME: &'static str = "enum-demo";
            type Value = Intensity;
        }

        assert_eq!(store.try_flag_value::<EnumDemo>(cx), Some(Intensity::High));
    }

    #[gpui::test]
    fn unknown_variant_key_resolves_to_none(cx: &mut App) {
        init_settings_store(cx);
        let store = FeatureFlagStore::default();
        set_override("enum-demo", "nonsense", cx);

        struct EnumDemo;
        impl FeatureFlag for EnumDemo {
            const NAME: &'static str = "enum-demo";
            type Value = Intensity;
        }

        assert_eq!(store.try_flag_value::<EnumDemo>(cx), None);
    }

    #[gpui::test]
    fn on_override_enables_flag(cx: &mut App) {
        init_settings_store(cx);
        let store = FeatureFlagStore::default();
        set_override(DemoFlag::NAME, "on", cx);
        assert!(store.has_flag::<DemoFlag>(cx));
    }

    /// No rule applies, so the store's `try_flag_value` returns `None`. The
    /// `FeatureFlagAppExt::flag_value` path (used by most callers) falls
    /// back to [`Default`], which for `PresenceFlag` is `Off`.
    #[gpui::test]
    fn presence_flag_defaults_to_off(cx: &mut App) {
        init_settings_store(cx);
        let store = FeatureFlagStore::default();
        assert_eq!(store.try_flag_value::<DemoFlag>(cx), None);
        assert_eq!(PresenceFlag::default(), PresenceFlag::Off);
    }
}
