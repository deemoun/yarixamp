use super::*;

unsafe extern "C" {
    fn desktop_secret(
        account: *const c_char,
        value: *const c_char,
        result: *mut *mut c_char,
    ) -> i32;
}

pub(super) fn key(root: &Path, r: &Record, field: &str) -> Result<CString> {
    Ok(CString::new(
        json!([root.canonicalize()?, r.folder, r.id, field]).to_string(),
    )?)
}
pub(super) fn access(account: CString, value: Option<&str>) -> Result<Option<String>> {
    let text = value.map(CString::new).transpose()?;
    let mut result = std::ptr::null_mut();
    let code = unsafe {
        desktop_secret(
            account.as_ptr(),
            text.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
            &mut result,
        )
    };
    if code != 0 {
        return Err(format!("Keychain operation failed ({code})").into());
    }
    Ok(unsafe { owned(result) }
        .map(String::from_utf8)
        .transpose()?)
}
pub(super) fn forget(root: &Path, r: &Record) -> Result<()> {
    for k in &r.remembered {
        access(key(root, r, k)?, Some(""))?;
    }
    Ok(())
}
impl Entry {
    pub(super) fn restore_secrets(&mut self, r: &Record) -> Result<()> {
        for field in &r.remembered {
            if self.transient.contains_key(field)
                || !self
                    .package
                    .as_ref()
                    .and_then(|p| p.general.as_ref())
                    .is_some_and(|g| {
                        g.settings
                            .iter()
                            .any(|s| s.kind == "secret" && s.key == *field)
                    })
            {
                continue;
            }
            if let Some(text) = access(
                key(self.path.parent().unwrap().parent().unwrap(), r, field)?,
                None,
            )? {
                self.transient.insert(field.clone(), json!(text));
            }
        }
        Ok(())
    }
}
impl Manager {
    pub(super) fn remember(
        &mut self,
        i: usize,
        field: &str,
        value: &str,
        remember: bool,
    ) -> Result<()> {
        let mut next = self.registry.clone();
        let r = &mut next.packages[i];
        if r.id == "com.yarixamp.plugin.remote" {
            return Ok(());
        }
        let account = key(&self.root, r, field)?;
        if remember {
            access(account, Some(value))?;
            if !r.remembered.insert(field.into()) {
                return Ok(());
            }
        } else if r.remembered.remove(field) {
            access(account, Some(""))?;
        } else {
            return Ok(());
        }
        if let Err(err) = self.save(next) {
            if remember {
                access(
                    key(&self.root, &self.registry.packages[i], field)?,
                    Some(""),
                )?;
            }
            return Err(err);
        }
        Ok(())
    }
}
