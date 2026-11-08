# The Dark Factory: `<project>/family/bevy_siren/`

`bevy_dark_factory`'s audio panel hosts this crate as an optional family feature, and the files it reads are **this
crate's own types**, one file per type — never a second schema. The mix table is a settings resource,
`family/bevy_siren/SirenSettings.ron`:

```ron
(
    master_db: 0.0,
    max_voices: 32,
    buses: [
        (name: "Music", gain_db: -2.0),
        (name: "Effects", max_voices: 16),
        (name: "Ambience", gain_db: -6.0),
        (name: "Dialogue", max_voices: 2),
    ],
    ducks: [
        (source: "Dialogue", target: "Music", by_db: -8.0, hold_s: 0.25, fade_s: 0.6),
    ],
)
```

and the cue table is a data file beside it, `family/bevy_siren/CueTable.ron`:

```ron
(
    cues: [
        (name: "footstep.grass", sounds: [(sound: "step_01"), (sound: "step_02")], gain_db: -4.0),
    ],
)
```

`SirenSettings` and `ReverbSettings` meet the family's machine plate (rule 3: `Reflect`, `Default` and the serde
reflect pair), so the editor and a game's `BlueprintLivePlugin` apply `SirenSettings.ron` to the running resource by
reflection, and a field the crate adds is a field they read without a migration. `CueTable` is read through its own
`serde` derive.

## What the panel reads

- Each bus's level from `SirenMix::db`, its duck from `ducked`, and its live voices from `voices` — the same numbers a
  game's own meter reads.
- The log tail from `SirenLog`, so "why is the music quiet" has an answer on screen.
- `SirenSettings::problems()` and `CueTable::problems()`, on the status line. A file that does not parse is a problem
  message, never a silent default.

## What the panel writes

- An edit to a bus or a duck: one `family_set` on `SirenSettings.ron`; an edit to a cue: `CueTable.ron`, through `to_ron`.
- An **Audition** on the selected cue: `Play::cue(name)`, which the panel's own log then shows as `Played` or
  `Refused` — the panel hears through the same door a game does.
- A settings change is a `Resource` write, so the running editor's own mix follows the panel while it is open.

## The pin

The editor depends on this crate by git revision, never by path:

```toml
bevy_siren = { git = "https://github.com/dark-incorporated/bevy_siren", rev = "<sha>", features = ["serde"], optional = true }
```

and a feature named after the crate, off by default, so a project that lists no family crate pays nothing.

## The two-way street

This crate is canonical: a change the editor needs is made **here**, in its own commit with its own test, requested as
an issue on this repository labelled `consumer` and `consumer:bevy_dark_factory`. The editor never patches, wraps or vendors
a copy. The mirror image is in `bevy_dark_factory`'s `.omp/commands/build-loop.md`: a sound need the editor cannot express
goes to this repository as an `S-NN` issue, and the editor item waits with `Needs: bevy_siren#N` until a commit here
closes it, then moves its `rev` pin.
