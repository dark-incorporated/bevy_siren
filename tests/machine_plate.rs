//! The machine plate: every system this crate adds is in [`SirenSystems`], the settings resources and
//! the public components are reflected, and the settings carry `Default` (and serde, with the feature).
//!
//! System names are the full path only with Bevy's `debug` feature, which the dev-dependency turns on;
//! the test asserts it found crate systems so a build without the feature cannot pass vacuously.

use std::any::TypeId;

use bevy::ecs::schedule::Schedules;
use bevy::prelude::*;
use bevy_siren::mix::Applied;
use bevy_siren::{
    Compensation, Completes, MixerVoice, MusicVoice, Samples, SirenPlugins, SirenSettings, SirenSystems,
    Stopping, Voice, VoiceOwner,
};

const CRATE: &str = "bevy_siren::";

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<AudioSource>()
        .add_plugins(SirenPlugins);
    app.update();
    app
}

#[test]
fn machine_plate_every_system_is_in_the_root_set() {
    let app = app();
    let sets = [SirenSystems::Choose, SirenSystems::Play, SirenSystems::Adopt, SirenSystems::Mix]
        .map(|set| set.intern());
    let schedules = app.world().resource::<Schedules>();
    let mut seen = 0;
    let mut stray = Vec::new();
    for (_label, schedule) in schedules.iter() {
        let Ok(systems) = schedule.systems() else { continue };
        let members: Vec<_> =
            sets.iter().filter_map(|set| schedule.graph().systems_in_set(*set).ok()).collect();
        for (key, system) in systems {
            let name = system.name().to_string();
            if !name.starts_with(CRATE) {
                continue;
            }
            seen += 1;
            if !members.iter().any(|m| m.contains(&key)) {
                stray.push(name);
            }
        }
    }
    assert!(seen > 0, "no system named `{CRATE}*` found; is Bevy's `debug` feature on?");
    assert!(stray.is_empty(), "systems outside SirenSystems: {stray:?}");
}

fn assert_settings(app: &App, name: &str, id: TypeId) {
    let registry = app.world().resource::<AppTypeRegistry>().read();
    assert!(registry.get_type_data::<ReflectResource>(id).is_some(), "{name} has no ReflectResource");
    assert!(registry.get_type_data::<ReflectDefault>(id).is_some(), "{name} has no ReflectDefault");
    #[cfg(feature = "serde")]
    {
        assert!(registry.get_type_data::<ReflectSerialize>(id).is_some(), "{name} has no ReflectSerialize");
        assert!(
            registry.get_type_data::<ReflectDeserialize>(id).is_some(),
            "{name} has no ReflectDeserialize"
        );
    }
}

#[test]
fn machine_plate_settings_are_reflected() {
    let app = app();
    assert_settings(&app, "SirenSettings", TypeId::of::<SirenSettings>());
    #[cfg(feature = "semantic")]
    assert_settings(&app, "ReverbSettings", TypeId::of::<bevy_siren::semantic::reverb::ReverbSettings>());
}

#[test]
fn machine_plate_components_are_reflected() {
    let app = app();
    let registry = app.world().resource::<AppTypeRegistry>().read();
    for (name, id) in [
        ("Voice", TypeId::of::<Voice>()),
        ("Stopping", TypeId::of::<Stopping>()),
        ("Applied", TypeId::of::<Applied>()),
        ("Compensation", TypeId::of::<Compensation>()),
        ("VoiceOwner", TypeId::of::<VoiceOwner>()),
        ("Samples", TypeId::of::<Samples>()),
        ("MixerVoice", TypeId::of::<MixerVoice>()),
        ("Completes", TypeId::of::<Completes>()),
        ("MusicVoice", TypeId::of::<MusicVoice>()),
    ] {
        assert!(registry.get_type_data::<ReflectComponent>(id).is_some(), "{name} has no ReflectComponent");
    }
}
