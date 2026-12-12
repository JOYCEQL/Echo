//! Editable examples for a new library, written through the normal Markdown store.
use crate::{
    doc_core::{DocBlockKind as K, DocDocument, NoteFormat, RichText, TextMarks},
    model::Note,
    storage::Store,
    table_data::TableData,
};

pub const NOTEBOOKS: &str = "Work,Product,Design,Study,Life,Ideas";
const IMAGE: &str = "images/welcome-walk.png";

fn paragraph(doc: &mut DocDocument, kind: K, text: &str) {
    let b = doc.new_block(kind, text);
    doc.blocks.push(b);
}
fn heading(doc: &mut DocDocument, level: u8, text: &str) {
    paragraph(doc, K::Heading { level }, text);
}
fn container(doc: &mut DocDocument, kind: K, text: &str) {
    let child = doc.new_block(K::Text, text);
    let block = doc.new_container(kind, child);
    doc.blocks.push(block);
}

fn route_image(doc: &mut DocDocument, width: f32) {
    paragraph(doc, K::Image { src: IMAGE.into(), width: Some(width),
        caption: "A weekend walk from the bookshop to the bakery by way of the river".into() }, "");
}

fn itinerary(doc: &mut DocDocument) {
    let rows = [["Stop", "Time", "Plan"], ["Bookshop", "15 min", "Pick a short book"],
        ["Riverside", "30 min", "Read on a bench"], ["Bakery", "15 min", "Buy two cinnamon rolls"]];
    paragraph(doc, K::Table(TableData {
        rows: rows.into_iter().map(|row| row.into_iter().map(String::from).collect()).collect(),
        widths: vec![1., 1., 1.6], align: vec![0, 0, 0],
    }), "");
}

fn guide() -> DocDocument {
    let mut doc = DocDocument::empty();
    doc.title = RichText::plain("Welcome to Echo");
    doc.blocks.clear();
    paragraph(&mut doc, K::Text, "This is your Work space. Documents and whiteboards live on your computer, so you can edit them offline. Try writing a plan on this page, then open Weekend Walk to arrange the same ideas on a whiteboard. Both pages are yours to change.");
    heading(&mut doc, 2, "Start with a small plan");
    paragraph(&mut doc, K::Text, "If you had an hour to spare on Saturday, where would you go? Click the sentence below and change the destination. Echo saves as you type.");
    let mut sentence = doc.new_block(K::Text, "");
    sentence.text.push("On Saturday I’ll stop at ", TextMarks::default());
    sentence.text.push("the bookshop by the river", TextMarks { bold: true, ..Default::default() });
    sentence.text.push(" and pick a book I can finish on a park bench.", TextMarks::default());
    doc.blocks.push(sentence);
    paragraph(&mut doc, K::Todo { done: false }, "Check this box when you’ve changed the destination");
    heading(&mut doc, 2, "Give your document an outline");
    paragraph(&mut doc, K::Text, "Type / on a new line and choose a heading. Use headings for sections and smaller headings for topics within them. Click the arrow beside a heading to fold its section.");
    heading(&mut doc, 3, "What to bring");
    let mut bag = doc.new_block(K::Bullet, "A canvas tote");
    bag.children.push(doc.new_block(K::Bullet, "Leave room for a book and a couple of rolls"));
    doc.blocks.push(bag);
    paragraph(&mut doc, K::Bullet, "A water bottle and a pencil");
    paragraph(&mut doc, K::Text, "Press Enter at the end of the list to add something you’d bring. Tab indents an item and Shift + Tab moves it back. Select a few words to make them bold, highlight them, or add a link.");
    container(&mut doc, K::Quote, "“The bookshop stays open late,” my friend said. “The cinnamon rolls go fast.”");
    container(&mut doc, K::Callout { emoji: "💡".into(), palette: "orange".into() }, "Use a quote for someone else’s words and a callout for something you want to remember. Click the callout icon to change its color.");
    paragraph(&mut doc, K::Divider, "");
    heading(&mut doc, 2, "Add a map and an itinerary");
    paragraph(&mut doc, K::Text, "Click the map and drag a corner to resize it. Try left, center, and right alignment. To add your own photo, type / on a blank line and choose Image.");
    route_image(&mut doc, 440.);
    paragraph(&mut doc, K::Text, "These three stops add up to an hour. Change a time in the table, then press Tab to move to the next cell.");
    itinerary(&mut doc);
    heading(&mut doc, 3, "Keep a list you can copy");
    paragraph(&mut doc, K::Text, "A code block keeps your line breaks. Click Copy to take this JSON itinerary with you. The / menu also has Mermaid diagrams and math blocks for technical notes.");
    paragraph(&mut doc, K::Code { lang: "JSON".into(), wrap: true }, r#"{
  "stops": ["Bookshop", "Riverside", "Bakery"],
  "minutes": 60
}"#);
    heading(&mut doc, 2, "Make a page of your own");
    for step in ["Click + below the spaces in the sidebar. Name your new space Weekend and keep your walking plans there.",
        "Choose New page in the upper right and start a document. For ideas you want to move around, choose a whiteboard and sketch the connections between your ideas.",
        "Use the import button beside New page or drag a Markdown file into the window. To export a note, open its page menu and choose Export Markdown."] {
        paragraph(&mut doc, K::Ordered { start: None }, step);
    }
    paragraph(&mut doc, K::Text, "Click the magnifying glass to search titles and text. Restore deleted pages in Settings → Trash. To back up your spaces, open the data folder from Settings → Local data, quit Echo, and copy the folder. It includes your pictures and whiteboards.");
    heading(&mut doc, 2, "Try the whiteboard");
    paragraph(&mut doc, K::Text, "Open Weekend Walk from the sidebar. Select a stop to move it, or draw your own route with the pen.");
    doc
}

fn note(id: &str, title: &str, preview: &str, format: NoteFormat) -> Note {
    Note { id: id.into(), notebook: "Work".into(), original_book: "Work".into(), parent_id: None,
        title: title.into(), preview: preview.into(),
        stamp: "Just now".into(), updated: crate::model::now(), board: None, pan: [0., 0.],
        editor_version: 7, format, doc: None }
}

pub fn notes() -> Result<Vec<Note>, String> {
    let doc = guide();
    let mut document = note("welcome-document", &doc.title.text, &doc.preview_text(), NoteFormat::Document);
    document.doc = Some(doc);

    let mut board = note("welcome-board", "Weekend Walk", "Bookshop · Riverside · Bakery", NoteFormat::Whiteboard);
    board.board = Some(crate::board::example());
    Ok(vec![document, board])
}

pub fn initialize(store: &mut Store) -> Result<Vec<Note>, String> {
    let notes = notes()?;
    std::fs::write(store.root.join(IMAGE), include_bytes!("../assets/welcome-walk.png")).map_err(|e| e.to_string())?;
    store.save_with_preferences(&notes, &notes[0].id, &[("book_order", NOTEBOOKS)])?;
    Ok(notes)
}
