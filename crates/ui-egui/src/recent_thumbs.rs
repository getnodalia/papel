//! Thumbnails of the recent files on Home and Open, from the shared `nodalia_theme::thumbs`: the
//! first page, drawn on a background thread, cached by path, size and time, and bounded. Files that
//! need a password or cannot be read, and the web build, keep the icon.

use std::path::Path;
use std::sync::Arc;

use nodalia_theme::thumbs::{self, Thumbnail, Thumbs};
use papel_render::{PageRenderer, RenderConfig, RenderRequest};

/// Files larger than this keep the icon: the whole file is read to draw its first page.
const MAX_BYTES: u64 = 64 * 1024 * 1024;

/// The store behind the Recent list. In memory until the desktop app asks for the disk cache
/// ([`crate::PapelApp::cache_recent_thumbnails`]), so tests and tools never write to it.
pub(crate) struct RecentThumbs(Thumbs);

impl Default for RecentThumbs {
    fn default() -> Self {
        Self(Thumbs::in_dir(None, Arc::new(render)))
    }
}

impl RecentThumbs {
    pub(crate) fn on_disk() -> Self {
        Self(Thumbs::new("papel", Arc::new(render)))
    }

    /// The thumbnail of `path` (its texture and size) once it is drawn; the first call starts it.
    pub(crate) fn get(&mut self, ctx: &egui::Context, path: &str) -> Option<(egui::TextureId, egui::Vec2)> {
        self.0.get(ctx, path)
    }

    pub(crate) fn set_enabled(&mut self, on: bool) {
        if self.0.enabled() != on {
            self.0.set_enabled(on);
        }
    }

    /// Forget every thumbnail, in memory and on disk.
    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    pub(crate) fn cache_bytes(&self) -> u64 {
        self.0.cache_bytes()
    }
}

/// Read a PDF and draw its first page. The cache is saved, so the configuration is the default one,
/// which never draws with a font installed on the machine (AGENTS.md §1.2, §1.4).
fn render(path: &Path) -> Option<Thumbnail> {
    if std::fs::metadata(path).ok()?.len() > MAX_BYTES {
        return None;
    }
    let mut renderer = PageRenderer::new(Arc::new(std::fs::read(path).ok()?), RenderConfig::default());
    let (w, h) = renderer.page_size(0)?;
    // Twice the thumbnail's size, then averaged down, so small text turns into even grey lines.
    let scale = 2.0 * thumbs::SIZE as f32 / w.max(h);
    let page = renderer.render(RenderRequest { scale, preview: true, ..Default::default() });
    if page.error.is_some() {
        return None;
    }
    Thumbnail::fit(page.width, page.height, &page.rgba)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    /// A one-page PDF with a black square in the middle.
    fn black_square() -> Vec<u8> {
        let content = "0 g 50 50 100 100 re f";
        let objects = [
            "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
            "<</Type/Pages/Kids[3 0 R]/Count 1>>".to_owned(),
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 200]/Contents 4 0 R>>".to_owned(),
            format!("<</Length {}>>stream\n{content}\nendstream", content.len()),
        ];
        let (mut pdf, mut xref) = ("%PDF-1.7\n".to_owned(), String::new());
        for (i, object) in objects.iter().enumerate() {
            xref += &format!("{:010} 00000 n \n", pdf.len());
            pdf += &format!("{} 0 obj\n{object}\nendobj\n", i + 1);
        }
        let start = pdf.len();
        pdf += &format!("xref\n0 5\n0000000000 65535 f \n{xref}");
        pdf += &format!("trailer<</Size 5/Root 1 0 R>>\nstartxref\n{start}\n%%EOF");
        pdf.into_bytes()
    }

    #[test]
    fn the_first_page_is_drawn_and_unreadable_files_are_not() {
        let dir = std::env::temp_dir().join(format!("papel-recent-thumbs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("square.pdf");
        std::fs::write(&path, black_square()).unwrap();
        let drawn = render(&path).expect("a thumbnail");
        assert_eq!(drawn.width.max(drawn.height), thumbs::SIZE);
        let ink = drawn.rgba.as_chunks::<4>().0.iter().filter(|p| p[0] < 200).count();
        assert!(ink > 10_000, "the page's square, not a blank page: {ink}");

        let junk = dir.join("junk.pdf");
        std::fs::write(&junk, b"%PDF-1.7\nnot a document").unwrap();
        assert!(render(&junk).is_none());
        assert!(render(&dir.join("gone.pdf")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
