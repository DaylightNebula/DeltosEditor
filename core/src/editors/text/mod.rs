use std::{path::PathBuf, sync::Arc};

use anarchy::*;
use gearbox::{App, Plugin, anyhow, ui::*};
use winit::keyboard::Key;

use crate::{DeltosEditor, editors::FileEditor, notify::NotifyLevel, sources::{BoxFuture, Source, TaskResult, is_conflict}, theme::Theme};
use uuid::Uuid;

pub mod tokenizer;

pub use tokenizer::*;

/// Marks the node holding an open file's text.
///
/// Fields:
/// * source: ID of the `Source` the file was loaded from and is saved to.
/// * path: Path of the file inside its source.
/// * dirty: Whether the text has unsaved changes.
/// * read_only: Whether the file opened read only, so it is never saved.
/// * version: Version of the file in its source when it was loaded or last saved, if the
///   source tracks versions.  Saves only write over this version.
/// * crlf: Whether the file had `\r\n` line endings.  Its text is edited with `\n` endings and
///   saved with `\r\n` again.
#[derive(Debug, Clone, Component)]
pub struct OpenFile {
    pub source: Uuid,
    pub path: PathBuf,
    pub dirty: bool,
    pub read_only: bool,
    pub version: Option<String>,
    pub crlf: bool,
}

/// Plugin to initialize a simple text editor into the Deltos editor.
/// This editor will initialize as a default editor when no default is
/// set at the time this plugins startup system is run.
pub struct SimpleTextDeltosEditorPlugin;
impl Plugin for SimpleTextDeltosEditorPlugin {
    fn build(self, app: App) -> App {
        app .on_startup(|mut editor: ResMut<DeltosEditor>| {
                editor.add_editor(Box::new(SimpleTextDeltosEditor), true);
            })
            .on_render_update(mark_dirty)
            .on_render_update(save_files)
            .on_render_update(update_spans)
    }
}

#[derive(Component, Debug)]
pub struct SimpleTextEditorMarker;

/// Edits any file as plain text.
/// (Not called `TextEditor`, because gearbox::ui already exports that name.)
#[derive(Debug)]
pub struct SimpleTextDeltosEditor;

impl SimpleTextDeltosEditor {
    /// Builds the text area for an open file, which can't be edited if the file is read only.
    fn text_area(theme: &Theme, font: Arc<SDFFont>, text: String, file: OpenFile) -> UiBundle {
        let mut input = TextInput::new(&text).multiline();
        input.disabled = file.read_only;

        let mut text_comp = Text::new(font, "", theme.bg_8, 14.0);
        text_comp.set_line_numbers(true);

        UiBundle::new(
            Node::new()
                .grow(1.0)
                .width(Val::Percent(1.0))
                .min_width(px(0.0))
                .min_height(px(0.0))
                .padding(Rect::single(px(12.0)))
                .background(theme.bg_0)
                .border(1.5, theme.bg_4)
        )
        .text(text_comp)
        .spans(Self::gen_highlight_spans(&text, theme))
        .with(input)
        .with(file)
        .with(SimpleTextEditorMarker)
        .interactive()
    }

    /// Tokenizes the given string, then convert those tokens to text spans with the correct
    /// colors to generate a vector of text spans.
    fn gen_highlight_spans(text: &str, theme: &Theme) -> Vec<TextSpan> {
        return Token::tokenize(text)
            .into_iter()
            .map(|token| {
               TextSpan::new(token.range)
                   .color(token.kind.color(theme))
            })
            .collect();
    }
}

impl FileEditor for SimpleTextDeltosEditor {
    fn name(&self) -> String { "Text".into() }

    fn file_types(&self) -> Vec<String> {
        ["txt", "md"].map(String::from).to_vec()
    }

    fn build_editor(&mut self, theme: &Theme, font: &Arc<SDFFont>, source: Arc<dyn Source>, path: PathBuf, read_only: bool) -> BoxFuture<'static, UiBundle> {
        let (theme, font) = (*theme, font.clone());
        Box::pin(async move {
            match source.read_file_text_versioned(path.clone()).await {
                Ok((text, version)) => {
                    // edit with `\n` endings, since a `\r` would show as a space at each line's end
                    let crlf = text.contains("\r\n");
                    let text = text.replace("\r\n", "\n");

                    let file = OpenFile { source: source.id(), path, dirty: false, read_only, version, crlf };
                    Self::text_area(&theme, font, text, file)
                }
                Err(err) => UiBundle::new(Node::new().padding(Rect::single(px(12.0))))
                    .text(Text::new(font, &format!("Couldn't open {}: {err:#}", path.display()), theme.red, 14.0)),
            }
        })
    }
}

/// Update spans of edited files
fn update_spans(world: World, changes: Event<ValueChange<String>>, editor: Res<DeltosEditor>) {
    for change in changes.read() {
        let Ok(Some((_open_file, mut node, _))) =
            world.get::<(&OpenFile, &mut Node, &SimpleTextEditorMarker)>(change.entity)
            else { continue };
        let Some(text) =
            node.style_mut().text_mut()
            else { continue };

        text.spans = SimpleTextDeltosEditor::gen_highlight_spans(change.value.as_str(), &editor.theme);
    }
}

/// Marks a file dirty when its text is edited.
fn mark_dirty(world: World, changed: Event<ValueChange<String>>) {
    for ValueChange { entity, .. } in changed.read() {
        if let Ok(Some(mut file)) = world.handle(entity).get::<&mut OpenFile>()
            && !file.read_only
        {
            file.dirty = true;
        }
    }
}

/// Writes every dirty, writable file back to its source in the background when save is
/// pressed.  Writes only replace the version of the file that was loaded, so a file changed
/// remotely isn't overwritten.
fn save_files(editor: Res<DeltosEditor>, input: Res<UiInput>, mut files: Query<(&'static OpenFile, &'static TextInput)>) {
    let command = if cfg!(target_os = "macos") { input.modifiers.super_key() } else { input.modifiers.control_key() };
    let pressed_s = input.keys.iter().any(|(key, _)| matches!(key, Key::Character(c) if c.eq_ignore_ascii_case("s")));
    if !(command && pressed_s) { return }

    while let Ok(Some((entity, (file, field)))) = files.next() {
        if !file.dirty || file.read_only { continue }
        let Ok(source) = editor.sources
            .get(&file.source)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("Couldn't save {}: its source is gone", file.path.display()))
            else { continue };

        // write the text with the file's own line endings, then mark the file saved if it wasn't
        // edited while writing
        let (path, text, version) = (file.path.clone(), field.text.clone(), file.version.clone());
        let saved = if file.crlf { text.replace('\n', "\r\n") } else { text.clone() };
        editor.tasks.spawn(Box::pin(async move {
            let result = source.write_file_text_if(path.clone(), saved, version).await;
            let apply: TaskResult = Box::new(move |world: &World, editor: &mut DeltosEditor| match result {
                Ok(version) => {
                    let unchanged = world.handle(entity)
                        .get::<&TextInput>()
                        .ok()
                        .flatten()
                        .is_some_and(|field| field.text == text);

                    if let Ok(Some(mut file)) = world.handle(entity).get::<&mut OpenFile>() {
                        file.version = version;
                        if unchanged { file.dirty = false }
                    }
                }

                Err(err) if is_conflict(&err) => editor.notify(NotifyLevel::Warning,
                    format!("{} changed remotely, so it wasn't saved. Reopen it to see the new version.", path.display())),
                Err(err) => editor.notify(NotifyLevel::Error, format!("Couldn't save {}: {err:#}", path.display())),
            });
            apply
        }));
    }
}
