use std::path::Path;

use image::DynamicImage;
use leptess::LepTess;
use meada_core::OcrExtractorConfig;
use tempfile::NamedTempFile;

use crate::backend::{OcrBackend, OcrError, OcrResult};

pub struct TesseractBackend {
    tessdata_dir: Option<String>,
    languages: String,
}

impl TesseractBackend {
    pub fn new(config: &OcrExtractorConfig) -> Result<Self, OcrError> {
        let tessdata_dir = config
            .tessdata_dir
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned());

        Ok(Self {
            tessdata_dir,
            languages: config.languages.clone(),
        })
    }

    fn tessdata_path(&self) -> Option<&str> {
        self.tessdata_dir.as_deref()
    }
}

impl OcrBackend for TesseractBackend {
    fn recognize(&self, image: &DynamicImage) -> Result<OcrResult, OcrError> {
        let temp = NamedTempFile::new().map_err(|err| {
            OcrError::RecognitionFailed(format!("failed to create temp file: {err}"))
        })?;
        let path = temp.path().to_path_buf();

        image.save(&path).map_err(|err| {
            OcrError::RecognitionFailed(format!("failed to encode image for OCR: {err}"))
        })?;

        let tessdata = self.tessdata_path().map(Path::new);
        let languages = self.languages.clone();

        let text = run_tesseract(tessdata, &languages, &path)?;

        Ok(OcrResult {
            text,
            language: self.languages.clone(),
            backend: "tesseract",
        })
    }
}

fn run_tesseract(
    tessdata_dir: Option<&Path>,
    languages: &str,
    image_path: &Path,
) -> Result<String, OcrError> {
    let tessdata = tessdata_dir.map(|path| path.to_string_lossy().into_owned());
    let image_path = image_path.to_path_buf();
    let languages = languages.to_string();

    std::thread::spawn(move || {
        let mut lt = LepTess::new(tessdata.as_deref(), &languages).map_err(|err| {
            OcrError::RecognitionFailed(format!("failed to initialize tesseract: {err}"))
        })?;
        lt.set_image(image_path.to_string_lossy().as_ref()).map_err(|err| {
            OcrError::RecognitionFailed(format!("failed to load image in tesseract: {err}"))
        })?;
        lt.get_utf8_text().map_err(|err| {
            OcrError::RecognitionFailed(format!("tesseract OCR failed: {err}"))
        })
    })
    .join()
    .map_err(|_| OcrError::RecognitionFailed("tesseract task panicked".to_string()))?
}
