use super::*;
fn destination(root: &Path, name: &Path) -> Result<PathBuf> {
    let mut folder = root.to_owned();
    for component in name.parent().unwrap().iter() {
        folder.push(component);
        if let Err(e) = fs::create_dir(&folder)
            && e.kind() != std::io::ErrorKind::AlreadyExists
        {
            return Err(e.into());
        }
        if !folder.symlink_metadata()?.is_dir() {
            return Err("Unsafe CD output folder".into());
        }
    }
    Ok(folder)
}

impl Disc {
    fn name(&self, pattern: &str, song: &Song) -> Result<PathBuf> {
        let clean = |value: &str, fallback: &str| {
            let value = value.replace(['/', ':', '\0', '\r', '\n'], "-");
            let trimmed = value.trim();
            if trimmed.trim_matches('.').is_empty() {
                fallback.to_owned()
            } else {
                trimmed.to_owned()
            }
        };
        let mut path = PathBuf::new();
        for part in pattern.split('/') {
            let mut name = String::new();
            let mut rest = part;
            while let Some((prefix, tail)) = rest.split_once('<') {
                name.push_str(prefix);
                let (key, after) = tail.split_once('>').ok_or("Unclosed naming token")?;
                name.push_str(&match key.to_ascii_lowercase().as_str() {
                    "artist" => clean(&song.track.artist, "Unknown Artist"),
                    "album" => clean(&self.album, "Audio CD"),
                    "title" => clean(&song.track.title, &format!("Track {}", song.number)),
                    "year" => clean(&self.year, ""),
                    "#" => format!("{:02}", song.number),
                    _ => return Err("Unknown naming token".into()),
                });
                rest = after;
            }
            name.push_str(rest);
            let name = name.trim();
            if name.is_empty() {
                continue;
            }
            if name.starts_with('.')
                || name.contains([':', '\0', '\r', '\n'])
                || name.len() > 230
                || path.components().count() >= 10
            {
                return Err("Invalid CD output name".into());
            }
            path.push(name)
        }
        if path.as_os_str().is_empty() {
            return Err("Empty CD output name".into());
        }
        Ok(path)
    }
    pub(super) fn rip(
        &self,
        opts: &Options,
        out: &Output,
        total: usize,
        cancel: &AtomicBool,
        mut send: impl FnMut(Message),
    ) -> Result<String> {
        #[cfg(not(test))]
        let host = offline::helper();
        #[cfg(test)]
        let host = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../build/YarixAmp Desktop.app/Contents/Helpers/PluginHost");
        let mut files = vec![];
        let mut errors = vec![];
        for (i, song) in self.songs.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            send(Message::Writer(Update::Progress(format!(
                "Ripping {}/{} — {}",
                i + 1,
                self.songs.len(),
                song.track.display_name()
            ))));
            let result = (|| -> Result<PathBuf> {
                if !self.current() {
                    return Err("Disc changed or ejected".into());
                }
                let name = self.name(&opts.pattern, song)?;
                let mut track_out = out.clone();
                track_out.folder = destination(&out.folder, &name)?;
                let tags = opts.tags.then(|| {
                    let mut fields = Fields::default();
                    fields[..7].clone_from_slice(&[
                        song.track.title.clone(),
                        song.track.artist.clone(),
                        self.album.clone(),
                        self.artist.clone(),
                        self.year.clone(),
                        song.number.to_string(),
                        total.to_string(),
                    ]);
                    fields[11] = "Extracted by YarixAmp".into();
                    fields
                });
                track_out.convert(
                    &song.track,
                    cancel,
                    &host,
                    Some((
                        name.file_name().unwrap().to_str().unwrap(),
                        u64::from(song.sectors) * 588,
                        tags,
                    )),
                )
            })();
            match result {
                Ok(path) => files.push(path),
                Err(e) => errors.push(format!("Track {}: {e}", song.number)),
            }
        }
        if opts.library && !files.is_empty() {
            let name = (opts.collection && files.len() == total).then(|| {
                if self.album.is_empty() {
                    "Audio CD".to_owned()
                } else if self.artist.is_empty() {
                    self.album.clone()
                } else {
                    format!("{} - {}", self.artist, self.album)
                }
            });
            send(Message::Ripped(files.clone(), name))
        }
        let mut summary = format!(
            "Saved {} of {} tracks in {}",
            files.len(),
            self.songs.len(),
            out.folder.display()
        );
        if cancel.load(Ordering::Relaxed) {
            return Ok(format!("Canceled. {summary}"));
        }
        if files.len() == total
            && (opts.m3u || opts.pls)
            && let Err(e) = self.playlists(opts, &files, out, cancel)
        {
            errors.push(format!("Playlist: {e}"))
        }
        for e in errors.iter().take(3) {
            summary.push('\n');
            summary.push_str(e)
        }
        Ok(summary)
    }
    fn playlists(
        &self,
        opts: &Options,
        files: &[PathBuf],
        out: &Output,
        cancel: &AtomicBool,
    ) -> Result<()> {
        use std::io::Write;
        let mut album = self.songs[0].clone();
        album.track.artist = self.artist.clone();
        let name = self.name(&opts.playlist, &album)?;
        let parent = files[0].parent().unwrap();
        let folder = if name.components().count() > 1 {
            destination(&out.folder, &name)?
        } else if files.iter().all(|f| f.parent() == Some(parent)) {
            parent.to_owned()
        } else {
            out.folder.clone()
        };
        let relative = |path: &Path| -> Result<String> {
            let mut base = folder.as_path();
            let mut prefix = String::new();
            while !path.starts_with(base) {
                base = base.parent().ok_or("No common playlist directory")?;
                prefix.push_str("../");
            }
            if prefix.is_empty() {
                prefix.push_str("./")
            }
            prefix.push_str(
                path.strip_prefix(base)?
                    .to_str()
                    .ok_or("Invalid playlist path")?,
            );
            Ok(prefix)
        };
        let entries = files
            .iter()
            .zip(&self.songs)
            .map(|(path, s)| {
                Ok(playlist::Entry {
                    title: s.track.display_name(),
                    location: relative(path)?,
                    duration: f64::from(s.sectors) / 75.,
                    ..Default::default()
                })
            })
            .collect::<Result<Vec<_>>>()?;
        for (enabled, ext, format) in [
            (opts.m3u, "m3u", playlist::Format::M3u),
            (opts.pls, "pls", playlist::Format::Pls),
        ] {
            if !enabled {
                continue;
            }
            let data =
                playlist::export(&entries, format, opts.extended).ok_or("Invalid playlist")?;
            let mut temp = tempfile::NamedTempFile::new_in(&folder)?;
            temp.write_all(data.as_bytes())?;
            temp.as_file().sync_all()?;
            let stage = temp.into_temp_path();
            publish(
                &stage,
                &folder,
                name.file_name().unwrap().to_str().unwrap(),
                ext,
                cancel,
            )?;
        }
        Ok(())
    }
}
