use super::*;

/// How a slice is marked on the test card.
pub(super) fn card_slice(slice: &xhape_project::mapping::Slice) -> CardSlice {
    let r = slice.input;
    CardSlice {
        name: slice.name.clone(),
        input: [r.x, r.y, r.width, r.height],
        card: slice.test_card.clone(),
        logo: None,
    }
}

/// The longest side an SVG logo is drawn at: a card's logo is a fraction of a screen.
const LOGO_LONGEST: u32 = 1024;

/// The logos read so far, by the id of the project's image; `None` for one that could not be.
static LOGOS: OnceLock<Mutex<HashMap<String, Option<Logo>>>> = OnceLock::new();

/// Forgets the logos that could not be read, which may be there now.
pub(super) fn retry_logos() {
    if let Some(known) = LOGOS.get() {
        known
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|_, logo| logo.is_some());
    }
}

/// Reads the image `id` of the project, once: FFmpeg decodes its first picture.
fn logo_for(session: &SharedSession, cache: &Path, id: &str) -> Option<Logo> {
    let known = LOGOS.get_or_init(Default::default);
    if let Some(found) = known.lock().unwrap_or_else(PoisonError::into_inner).get(id) {
        return found.clone();
    }
    let path = session
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .video_file(id, cache)
        .ok();
    let logo = path.and_then(|path| {
        let frame = xhape_video::first_frame(&path, LOGO_LONGEST).ok()?;
        Some(Logo {
            id: id.to_owned(),
            width: frame.width,
            height: frame.height,
            rgba: frame.rgba().into(),
        })
    });
    known
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(id.to_owned(), logo.clone());
    logo
}

/// Gives each slice that shows a logo its picture.
pub(super) fn with_logos(slices: &mut [CardSlice], session: &SharedSession, cache: &Path) {
    for slice in slices {
        if slice.card.show_logo && !slice.card.logo.is_empty() {
            slice.logo = logo_for(session, cache, &slice.card.logo);
        }
    }
}

/// What the test card says of a screen: its name and the size of its window in pixels.
pub(super) fn card_caption(name: &str, width: u32, height: u32) -> String {
    format!("{name}  {width} x {height}")
}

pub(super) fn title(name: &str) -> String {
    format!("Xhape video · {name}")
}

/// The test cards laid out on the composition for Advanced Output. Empty clears the overlay.
/// A little-endian u32 revision alone keeps the current overlay. When it changes, the revision
/// is followed by two little-endian u16 dimensions and RGBA, clear where no card is shown.
#[tauri::command]
pub async fn video_card_preview(
    app: AppHandle,
    output: State<'_, SharedVideoOutput>,
    screen: String,
    revision: u32,
) -> Result<tauri::ipc::Response, String> {
    let output = Arc::clone(&output);
    let bytes =
        tauri::async_runtime::spawn_blocking(move || output.card_preview(&app, &screen, revision))
            .await
            .map_err(|err| err.to_string())?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[derive(PartialEq)]
struct CardPreviewInput {
    size: (u32, u32),
    caption: String,
    everywhere: bool,
    slices: Vec<CardSlice>,
}

/// Keep one raster so unchanged cards cost neither a fresh render nor a full IPC response.
#[derive(Default)]
pub(super) struct CardPreview {
    input: Option<CardPreviewInput>,
    revision: u32,
    bytes: Vec<u8>,
}

impl CardPreview {
    fn response(&mut self, input: CardPreviewInput, revision: u32) -> Vec<u8> {
        if self.input.as_ref() != Some(&input) {
            let CardPreviewInput {
                size,
                caption,
                everywhere,
                slices,
            } = &input;
            let shown: Vec<_> = xhape_render::pattern::layout(slices, *size, caption)
                .into_iter()
                .zip(slices)
                .filter_map(|(card, slice)| (*everywhere || slice.card.show).then_some(card))
                .collect();
            // Match the output stage's detail while bounding portrait and landscape allocations.
            let width = 1280 * size.0 / size.0.max(size.1);
            let (width, height, rgba) = xhape_render::pattern::preview(&shown, *size, width);
            self.revision = self.revision.wrapping_add(1).max(1);
            self.bytes = Vec::with_capacity(rgba.len() + 8);
            self.bytes.extend_from_slice(&self.revision.to_le_bytes());
            self.bytes.extend_from_slice(&(width as u16).to_le_bytes());
            self.bytes.extend_from_slice(&(height as u16).to_le_bytes());
            self.bytes.extend_from_slice(&rgba);
            self.input = Some(input);
        }
        if revision == self.revision {
            self.revision.to_le_bytes().to_vec()
        } else {
            self.bytes.clone()
        }
    }
}

impl VideoOutputs {
    fn card_preview(&self, app: &AppHandle, screen: &str, revision: u32) -> Vec<u8> {
        let session = Arc::clone(&app.state::<SharedSession>());
        let size = composition_size(&session);
        let screens = session
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .video_screens();
        let Some(found) = screens.iter().find(|s| s.id == screen) else {
            return Vec::new();
        };
        let everywhere =
            self.controls.card.load(Ordering::Relaxed) || self.pattern.load(Ordering::Relaxed);
        let mut slices: Vec<CardSlice> = found
            .slices
            .iter()
            .filter(|slice| !slice.hidden)
            .map(card_slice)
            .collect();
        if slices.is_empty() {
            slices.push(CardSlice {
                name: found.name.clone(),
                input: [0.0, 0.0, 1.0, 1.0],
                card: Default::default(),
                logo: None,
            });
        }
        if !everywhere && !slices.iter().any(|slice| slice.card.show) {
            return Vec::new();
        }
        if let Ok(cache) = crate::video_commands::video_cache(app) {
            with_logos(&mut slices, &session, &cache);
        }
        self.card_preview
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .response(
                CardPreviewInput {
                    size,
                    caption: found.name.clone(),
                    everywhere,
                    slices,
                },
                revision,
            )
    }
}

/// The colour (`#rrggbb`) the test card of the slice at `index` takes when it names none.
#[tauri::command]
pub fn video_card_base(index: usize) -> String {
    let [r, g, b] = xhape_render::palette::default_base(index);
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Shows or hides the test pattern where there is no picture.
#[tauri::command]
pub fn video_output_pattern(output: State<'_, SharedVideoOutput>, on: bool) {
    output.pattern.store(on, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> CardPreviewInput {
        CardPreviewInput {
            size: (32, 2048),
            caption: "Screen".into(),
            everywhere: true,
            slices: vec![CardSlice {
                name: "Slice".into(),
                input: [0.0, 0.0, 1.0, 1.0],
                card: Default::default(),
                logo: None,
            }],
        }
    }

    #[test]
    fn portrait_preview_bounds_the_longer_side() {
        let bytes = CardPreview::default().response(input(), 0);
        assert_eq!(bytes.len(), 8 + 20 * 1280 * 4);
        assert_eq!(&bytes[4..8], &[20, 0, 0, 5]);
    }

    #[test]
    fn unchanged_preview_only_sends_the_revision() {
        let mut preview = CardPreview::default();
        let first = preview.response(input(), 0);
        assert_eq!(preview.response(input(), 1), first[..4]);

        let changed = CardPreviewInput {
            caption: "Renamed".into(),
            ..input()
        };
        let second = preview.response(changed, 1);
        assert_eq!(&second[..4], &2u32.to_le_bytes());
        assert_eq!(second.len(), first.len());
    }
}
