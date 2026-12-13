//! The Nintendo Switch (Horizon OS): no system clipboard. Added by YOUlauncher.
//!
//! Text copied in the game stays in this process, so copy and paste still work between the
//! game's own text fields. HTML keeps its plain-text alternative; images and file lists are
//! not kept.

#[cfg(feature = "image-data")]
use crate::common::ImageData;
use crate::common::Error;
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static TEXT: Mutex<Option<String>> = Mutex::new(None);

pub(crate) struct Clipboard;

impl Clipboard {
	pub(crate) fn new() -> Result<Clipboard, Error> {
		Ok(Clipboard)
	}
}

pub(crate) struct Get<'clipboard> {
	_clipboard: &'clipboard mut Clipboard,
}

impl<'clipboard> Get<'clipboard> {
	pub(crate) fn new(clipboard: &'clipboard mut Clipboard) -> Self {
		Self { _clipboard: clipboard }
	}

	pub(crate) fn text(self) -> Result<String, Error> {
		TEXT.lock().unwrap().clone().ok_or(Error::ContentNotAvailable)
	}

	pub(crate) fn html(self) -> Result<String, Error> {
		Err(Error::ContentNotAvailable)
	}

	#[cfg(feature = "image-data")]
	pub(crate) fn image(self) -> Result<ImageData<'static>, Error> {
		Err(Error::ContentNotAvailable)
	}

	pub(crate) fn file_list(self) -> Result<Vec<PathBuf>, Error> {
		Err(Error::ContentNotAvailable)
	}
}

pub(crate) struct Set<'clipboard> {
	_clipboard: &'clipboard mut Clipboard,
}

impl<'clipboard> Set<'clipboard> {
	pub(crate) fn new(clipboard: &'clipboard mut Clipboard) -> Self {
		Self { _clipboard: clipboard }
	}

	pub(crate) fn text(self, data: Cow<'_, str>) -> Result<(), Error> {
		*TEXT.lock().unwrap() = Some(data.into_owned());
		Ok(())
	}

	pub(crate) fn html(self, html: Cow<'_, str>, alt: Option<Cow<'_, str>>) -> Result<(), Error> {
		*TEXT.lock().unwrap() = Some(alt.unwrap_or(html).into_owned());
		Ok(())
	}

	#[cfg(feature = "image-data")]
	pub(crate) fn image(self, _data: ImageData) -> Result<(), Error> {
		Err(Error::ClipboardNotSupported)
	}

	pub(crate) fn file_list(self, _file_list: &[impl AsRef<Path>]) -> Result<(), Error> {
		Err(Error::ClipboardNotSupported)
	}
}

pub(crate) struct Clear<'clipboard> {
	_clipboard: &'clipboard mut Clipboard,
}

impl<'clipboard> Clear<'clipboard> {
	pub(crate) fn new(clipboard: &'clipboard mut Clipboard) -> Self {
		Self { _clipboard: clipboard }
	}

	pub(crate) fn clear(self) -> Result<(), Error> {
		*TEXT.lock().unwrap() = None;
		Ok(())
	}
}
