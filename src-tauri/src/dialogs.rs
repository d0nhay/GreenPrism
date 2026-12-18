use std::path::PathBuf;

pub async fn pick_open_file(
    title: &str,
    filter_name: &str,
    extensions: &[&str],
) -> Option<PathBuf> {
    let t = title.to_string();
    let fn_s = filter_name.to_string();
    let exts: Vec<String> = extensions.iter().map(|s| s.to_string()).collect();
    tokio::task::spawn_blocking(move || {
        let mut dlg = rfd::FileDialog::new().set_title(&t);
        if !exts.is_empty() {
            let ext_refs: Vec<&str> = exts.iter().map(|s| s.as_str()).collect();
            dlg = dlg.add_filter(&fn_s, &ext_refs);
        }
        dlg.pick_file()
    })
    .await
    .ok()
    .flatten()
}

pub async fn pick_open_files(
    title: &str,
    filter_name: &str,
    extensions: &[&str],
) -> Option<Vec<PathBuf>> {
    let t = title.to_string();
    let fn_s = filter_name.to_string();
    let exts: Vec<String> = extensions.iter().map(|s| s.to_string()).collect();
    tokio::task::spawn_blocking(move || {
        let mut dlg = rfd::FileDialog::new().set_title(&t);
        if !exts.is_empty() {
            let ext_refs: Vec<&str> = exts.iter().map(|s| s.as_str()).collect();
            dlg = dlg.add_filter(&fn_s, &ext_refs);
        }
        dlg.pick_files()
    })
    .await
    .ok()
    .flatten()
}

pub async fn pick_folder(title: &str, initial_dir: Option<PathBuf>) -> Option<PathBuf> {
    let t = title.to_string();
    tokio::task::spawn_blocking(move || {
        let mut dlg = rfd::FileDialog::new().set_title(&t);
        if let Some(d) = initial_dir {
            if d.is_dir() {
                dlg = dlg.set_directory(d);
            }
        }
        dlg.pick_folder()
    })
    .await
    .ok()
    .flatten()
}

pub async fn pick_save_file(
    title: &str,
    default_name: &str,
    filter_name: &str,
    extensions: &[&str],
) -> Option<PathBuf> {
    let t = title.to_string();
    let dn = default_name.to_string();
    let fn_s = filter_name.to_string();
    let exts: Vec<String> = extensions.iter().map(|s| s.to_string()).collect();
    tokio::task::spawn_blocking(move || {
        let mut dlg = rfd::FileDialog::new().set_title(&t).set_file_name(&dn);
        if !exts.is_empty() {
            let ext_refs: Vec<&str> = exts.iter().map(|s| s.as_str()).collect();
            dlg = dlg.add_filter(&fn_s, &ext_refs);
        }
        dlg.save_file()
    })
    .await
    .ok()
    .flatten()
}
