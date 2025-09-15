mod terminal;
mod editor;
use editor::Editor;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    
    let mut editor = Editor::new().unwrap();

    if args.len() > 1 {
        editor.load_file(&args[1]).unwrap();
    }

    editor.run();
}
