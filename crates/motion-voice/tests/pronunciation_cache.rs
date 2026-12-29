//! A pronunciation change re-makes exactly the lines whose spoken text changes;
//! everything else comes from the existing Kokoro content cache.
use motion_tts::{KokoroConfig, KokoroProvider, SpeechProvider};
use motion_voice::dialogue_jobs;
use std::{fs, path::Path, time::Duration};

const SOURCE: &str = "characters:\n  EMMA:\n    asset: characters/emma\n    voice:\n      provider: kokoro\n      preset: af_heart\n      language: en-us\n      speed: 1.0\nscenes:\n  - id: one\n    duration: 20\n    events:\n      - {type: speak, actor: EMMA, at: 1, text: \"Hello Aino.\"}\n      - {type: speak, actor: EMMA, at: 6, text: \"Ainola is closed.\"}\n  - id: two\n    duration: 20\n    events:\n      - {type: speak, actor: EMMA, at: 1, text: \"Nothing here.\"}\n      - {type: speak, actor: EMMA, at: 6, text: \"AINO, listen.\"}\n";

/// A stand-in sidecar that writes silence; no model is involved.
fn provider(root: &Path) -> KokoroProvider {
    fs::create_dir_all(root.join("voices")).unwrap();
    for name in ["config.json", "weights.pth", "voices/af_heart.pt"] {
        fs::write(root.join(name), b"fixture").unwrap();
    }
    let script = root.join("runtime.py");
    fs::write(
        &script,
        "import argparse,json,wave\np=argparse.ArgumentParser();p.add_argument('--request');p.add_argument('--response');a=p.parse_args()\nr=json.load(open(a.request))\nwith wave.open(r['output_path'],'wb') as w:\n w.setnchannels(1);w.setsampwidth(2);w.setframerate(24000);w.writeframes(bytes(480))\njson.dump({'ok':True,'protocol':1,'phonemes':''},open(a.response,'w'))\n",
    )
    .unwrap();
    KokoroProvider {
        config: KokoroConfig {
            python: "python3".into(),
            runtime_script: script,
            model_config: root.join("config.json"),
            model_weights: root.join("weights.pth"),
            voices_directory: root.join("voices"),
            cache_directory: root.join("cache"),
            model_version: "mock-v1".into(),
            timeout: Duration::from_secs(20),
        },
    }
}

/// `(came from the cache, cache key)` for every line.
fn speak(source: &str, provider: &KokoroProvider) -> Vec<(bool, String)> {
    let script = motion_script::parse(source).unwrap();
    dialogue_jobs(&script, Path::new("."))
        .unwrap()
        .into_iter()
        .map(|job| {
            let result = provider.synthesize(job.request).unwrap();
            (result.cached, result.cache_key)
        })
        .collect()
}

#[test]
fn only_lines_with_the_corrected_name_are_made_again() {
    let root = std::env::temp_dir().join(format!("pronunciation-cache-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let provider = provider(&root);
    let first = speak(SOURCE, &provider);

    let changed = motion_script::apply_pronunciation(SOURCE, "aino", Some("say: Eye no")).unwrap();
    let second = speak(&changed, &provider);
    let cached: Vec<bool> = second.iter().map(|line| line.0).collect();
    assert_eq!(cached, [false, true, true, false]);
    for (index, (before, after)) in first.iter().zip(&second).enumerate() {
        assert_eq!(before.1 == after.1, cached[index], "line {index}");
    }

    // An ARPAbet entry reaches no voice, so nothing is made again.
    let phones = motion_script::apply_pronunciation(SOURCE, "aino", Some("AY N OW")).unwrap();
    assert_eq!(
        speak(&phones, &provider)
            .iter()
            .map(|line| (line.0, &line.1))
            .collect::<Vec<_>>(),
        first.iter().map(|line| (true, &line.1)).collect::<Vec<_>>()
    );

    // Removing the correction finds the original audio again.
    let removed = motion_script::apply_pronunciation(&changed, "aino", None).unwrap();
    assert!(speak(&removed, &provider).iter().all(|line| line.0));
    fs::remove_dir_all(root).unwrap();
}
