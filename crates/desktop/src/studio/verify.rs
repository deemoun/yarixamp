use super::*;

fn skip_render(name: &str, error: &str, github_actions: bool) -> bool {
    github_actions && name == "milk" && error == GL_WINDOW_ERROR
}

#[test]
fn only_missing_milkdrop_context_is_optional_on_actions() {
    assert!(skip_render("milk", GL_WINDOW_ERROR, true));
    assert!(!skip_render("milk", GL_WINDOW_ERROR, false));
    assert!(!skip_render("avs", GL_WINDOW_ERROR, true));
    assert!(!skip_render("milk", "Cannot load projectM", true));
}

impl App {
    pub fn verify_studio(&mut self) {
        let root = self.profile.as_ref().unwrap().dir.join("MilkDrop");
        fs::create_dir_all(&root).unwrap();
        for (index, red) in [0.4, 1.0].iter().enumerate() {
            fs::write(root.join(format!("Test {index}.milk")),format!("[preset00]\nfDecay=0.98\nfWaveAlpha=1.0\nwave_r={red}\nwave_g=0.6\nwave_b=0.5\nob_size=0.15\nob_r={red}\nob_a=1.0\nper_pixel_1=zoom=1.02;\n")).unwrap();
        }
        let tone = std::array::from_fn(|i| (i as f32 * 0.03).sin());
        for name in ["avs", "goom", "milk", "avs"] {
            if let Err(error) = self.try_studio(name) {
                let actions = std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true");
                if skip_render(name, &error.to_string(), actions) {
                    eprintln!(
                        "::warning::MilkDrop render check skipped. {error}. Verify on a GPU-equipped Mac before release."
                    );
                    continue;
                }
                panic!("Failed to open {name} during Studio verification: {error}");
            }
            self.try_studio("studio-dock").unwrap();
            self.try_studio("studio-dock").unwrap();
            let studio = self.studio.as_mut().unwrap();
            unsafe { studio_probe() }
            let now = Instant::now();
            for i in 0..24 {
                if i == 12 {
                    studio.select(1).unwrap()
                }
                studio.draw(&tone).unwrap()
            }
            unsafe { studio_sync() }
            let elapsed = now.elapsed();
            assert!(unsafe { studio_lit() }, "No colored pixels from {name}");
            if name == "avs" {
                assert_eq!(studio.presets.len(), 6);
                let mut fireworks = 0;
                for _ in 0..studio.presets.len() {
                    studio.select(1).unwrap();
                    studio.draw(&tone).unwrap();
                    let model = editor::Editor::new(studio, 0).unwrap();
                    fireworks += model.fireworks(&studio.presets[studio.index]);
                }
                assert_eq!(fireworks, 1);
                editor::verify(studio).unwrap();
                let slot = if studio.dir.join("AVS/PRESET00.APH").exists() {
                    1
                } else {
                    0
                };
                studio.hotkey(&(32 + slot).to_string()).unwrap();
                studio.hotkey(&slot.to_string()).unwrap();
                let model = editor::Editor::new(studio, 0).unwrap();
                assert!(
                    model
                        .bytes()
                        .unwrap()
                        .windows(10)
                        .any(|w| w == b"x=i*2-1; y")
                );
                studio.action("studio-favorite").unwrap();
                studio.action("studio-favorite").unwrap();
                studio.draw(&tone).unwrap();
            }
            if name == "goom" {
                let mut o = studio.options.clone();
                o.width = 320;
                o.height = 240;
                o.cinema = true;
                o.fps = 15;
                studio.configure(o).unwrap();
                studio.action("studio-cube").unwrap();
                studio.action("studio-in").unwrap();
                studio.action("studio-zoom:2").unwrap();
                unsafe { studio_probe() }
                studio.delta = 1. / 30.;
                for _ in 0..120 {
                    studio.draw(&tone).unwrap()
                }
                assert!(unsafe { studio_lit() });
            }
            if name == "milk" {
                let mut o = studio.options.clone();
                o.retina = true;
                studio.configure(o).unwrap();
                studio.draw(&tone).unwrap();
                if let Some(folder) = std::env::var_os("YARIXAMP_TEST_MILK") {
                    let mut extra = vec![];
                    catalog(Path::new(&folder), "milk", 4, &mut extra).unwrap();
                    assert!(!extra.is_empty());
                    let count = extra.len();
                    let first = studio.presets.len();
                    studio.import(extra).unwrap();
                    for i in first..studio.presets.len() {
                        studio.select(i as isize - studio.index as isize).unwrap();
                        for _ in 0..8 {
                            studio.draw(&tone).unwrap()
                        }
                    }
                    unsafe { studio_sync() }
                    println!("Loaded and rendered {count} additional projectM presets");
                }
            }
            let paused = State {
                status: Status::Paused,
                ..Default::default()
            };
            studio.tick(&paused).unwrap();
            assert!(studio.last.is_none());
            println!("{name}: 24 frames and preset advance in {:?}", elapsed);
            self.try_studio("close").unwrap();
        }
    }
}
