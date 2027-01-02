use super::*;
use std::time::Instant;

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("koeta-batch-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(fs::canonicalize(path).unwrap())
    }
    fn out(&self) -> PathBuf {
        self.0.join("out")
    }
    fn project(&self, name: &str, seconds: f64) -> PathBuf {
        let source = format!(
            "project: {{fps: 10, width: 64, height: 64}}\ncharacters: {{}}\nscenes: [{{id: a, duration: {seconds}, events: [], composition: {{audio_cues: [{{id: door, asset: door.wav, at: 0}}]}}}}]\n"
        );
        if !self.0.join("door.wav").exists() {
            self.sound(0.5);
        }
        let path = self.0.join(format!("{name}.kilsat"));
        let document = motion_project::ProjectDocument::new(source).unwrap();
        motion_project::save_atomic(&path, &document).unwrap();
        path
    }
    fn sound(&self, level: f32) {
        motion_audio::write_wav(
            self.0.join("door.wav"),
            &motion_audio::AudioBuffer {
                sample_rate: 24_000,
                channels: 1,
                samples: vec![level; 1200],
            },
        )
        .unwrap();
    }
    fn job(&self, projects: &[PathBuf]) -> Job {
        Job {
            projects: projects.to_vec(),
            folder: self.out(),
            format: Format::Svg,
            ffmpeg: PathBuf::new(),
            config: Studio::default().kokoro_config(),
            piper_config: None,
            cancel: CancellationToken::new(),
        }
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn finish(job: &Job) -> Vec<Outcome> {
    let status = Mutex::new(Progress::default());
    run(job, &status, &export_episode).unwrap();
    let done = status.into_inner().unwrap().done;
    done.into_iter().map(|(_, outcome)| outcome).collect()
}

/// Every file of an output folder with its modification time and bytes.
fn snapshot(folder: &Path) -> Vec<(String, std::time::SystemTime, Vec<u8>)> {
    let mut files: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                entry.file_name().to_string_lossy().into_owned(),
                entry.metadata().unwrap().modified().unwrap(),
                fs::read(entry.path()).unwrap(),
            )
        })
        .collect();
    files.sort();
    files
}

fn exported(name: &str) -> Outcome {
    Outcome::Exported(name.into())
}
fn skipped(name: &str) -> Outcome {
    Outcome::Skipped(name.into())
}

#[test]
fn an_interrupted_queue_resumes_without_repeating_finished_episodes() {
    let folder = Folder::new("resume");
    let projects = [
        folder.project("yksi", 0.2),
        folder.project("kaksi", 0.3),
        folder.project("kolme", 0.2),
    ];
    let job = folder.job(&projects);
    let status = Mutex::new(Progress::default());
    // Cancelled while the second episode is being written.
    run(&job, &status, &|episode, destination, job, status| {
        if episode.name == "kaksi" {
            job.cancel.cancel();
        }
        export_episode(episode, destination, job, status)
    })
    .unwrap();
    let done = status.into_inner().unwrap().done;
    assert_eq!(done.len(), 2, "the third episode never started: {done:?}");
    assert_eq!(done[0].1, exported("yksi"));
    assert_eq!(done[1].1, Outcome::Cancelled);
    assert!(!folder.out().join("kaksi").exists());
    let first = snapshot(&folder.out().join("yksi"));
    assert!(first.iter().any(|f| f.0 == "audio.wav"));
    assert!(first
        .iter()
        .all(|f| !String::from_utf8_lossy(&f.2).contains(WORK_PREFIX)));

    // A killed process leaves a work folder with a partial file behind.
    fs::create_dir(folder.out().join(".kesken-1")).unwrap();
    fs::write(folder.out().join(".kesken-1/sequence.mp4"), b"half").unwrap();

    assert_eq!(
        finish(&folder.job(&projects)),
        [skipped("yksi"), exported("kaksi"), exported("kolme")]
    );
    assert_eq!(snapshot(&folder.out().join("yksi")), first);
    assert!(!folder.out().join(".kesken-1").exists());
    assert_eq!(
        finish(&folder.job(&projects)),
        [skipped("yksi"), skipped("kaksi"), skipped("kolme")]
    );
}

#[test]
fn a_changed_input_or_damaged_output_is_exported_again_beside_the_old_one() {
    let folder = Folder::new("changed");
    let projects = [folder.project("jakso", 0.2)];
    let job = folder.job(&projects);
    assert_eq!(finish(&job), [exported("jakso")]);
    let old = snapshot(&folder.out().join("jakso"));

    // The screenplay changes.
    folder.project("jakso", 0.4);
    assert_eq!(finish(&job), [exported("jakso 2")]);
    assert_eq!(snapshot(&folder.out().join("jakso")), old);

    // A referenced sound changes, the project file does not.
    folder.sound(0.25);
    assert_eq!(finish(&job), [exported("jakso 3")]);
    assert_eq!(finish(&job), [skipped("jakso 3")]);

    // Same length, different content; then a truncated and a missing file.
    let audio = folder.out().join("jakso 3/audio.wav");
    let mut bytes = fs::read(&audio).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    fs::write(&audio, &bytes).unwrap();
    assert_eq!(finish(&job), [exported("jakso 4")]);
    fs::write(folder.out().join("jakso 4/audio.wav"), b"RIFF").unwrap();
    assert_eq!(finish(&job), [exported("jakso 5")]);
    fs::remove_dir_all(folder.out().join("jakso 5")).unwrap();
    assert_eq!(finish(&job), [exported("jakso 5")]);

    // Another format is another export.
    let mut png = folder.job(&projects);
    png.format = Format::Png;
    assert_eq!(finish(&png), [exported("jakso 6")]);
}

#[test]
fn a_source_edited_during_export_is_not_recorded() {
    let folder = Folder::new("midway");
    let projects = [folder.project("jakso", 0.2)];
    let status = Mutex::new(Progress::default());
    run(
        &folder.job(&projects),
        &status,
        &|episode, destination, job, status| {
            export_episode(episode, destination, job, status)?;
            folder.project("jakso", 0.3);
            Ok(())
        },
    )
    .unwrap();
    let done = status.into_inner().unwrap().done;
    assert!(
        matches!(&done[0].1, Outcome::Failed(e) if e.contains("muuttui")),
        "{done:?}"
    );
    assert!(!folder.out().join("jakso").exists());
    assert!(!folder.out().join(".kesken-0").exists());
    assert_eq!(finish(&folder.job(&projects)), [exported("jakso")]);
}

#[test]
fn a_failing_episode_does_not_stop_the_queue_and_a_bad_ledger_does() {
    let folder = Folder::new("errors");
    let projects = [folder.0.join("puuttuu.kilsat"), folder.project("ok", 0.2)];
    let job = folder.job(&projects);
    let done = finish(&job);
    assert!(
        matches!(&done[0], Outcome::Failed(e) if e.contains("ei löydy")),
        "{done:?}"
    );
    assert_eq!(done[1], exported("ok"));

    fs::write(folder.out().join(LEDGER), b"{\"version\":1,").unwrap();
    let error = run(&job, &Mutex::new(Progress::default()), &export_episode).unwrap_err();
    assert!(error.contains("kirjanpitoa"), "{error}");

    let held = fs::File::create(folder.out().join(LOCK)).unwrap();
    held.lock().unwrap();
    let error = run(&job, &Mutex::new(Progress::default()), &export_episode).unwrap_err();
    assert!(error.contains("Toinen vientijono"), "{error}");
}

#[test]
fn a_finished_queue_frees_the_folder_while_a_copy_of_its_lock_handle_lives() {
    let folder = Folder::new("lock");
    let lock = FolderLock::take(&folder.0).unwrap();
    // What a process being started on another thread holds until its exec.
    let copy = lock.0.try_clone().unwrap();
    assert!(FolderLock::take(&folder.0).is_err());
    drop(lock);
    FolderLock::take(&folder.0).unwrap();
    drop(copy);
}

#[test]
fn the_studio_runs_the_queue_off_the_ui_thread() {
    let folder = Folder::new("ui");
    let mut studio = Studio::default();
    studio.export_format = Format::Svg;
    studio.batch_add(PathBuf::from("suhteellinen.kilsat"));
    assert!(studio.batch.projects.is_empty() && studio.batch.error.is_some());
    studio.batch_add(folder.project("jakso", 0.2));
    studio.start_batch();
    assert!(studio
        .batch
        .error
        .as_deref()
        .unwrap()
        .contains("tuloskansion"));
    studio.batch.folder = folder.out().to_string_lossy().into_owned();
    studio.start_batch();
    assert!(studio.busy, "other long jobs wait");
    let ctx = egui::Context::default();
    let deadline = Instant::now() + Duration::from_secs(20);
    while studio.batch.running.is_some() {
        studio.poll_batch(&ctx);
        assert!(Instant::now() < deadline, "batch timed out");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(!studio.busy);
    assert_eq!(studio.batch.results[0].1, exported("jakso"));
    assert_eq!(
        studio.status,
        "Vientijono valmis: 1 viety, 0 ohitettu, 0 epäonnistui."
    );
}
