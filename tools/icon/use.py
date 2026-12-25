"""puts the drawing called LOGO in make.py into lamp: the icon, the tiles, and the mark inside the app. python3 tools/icon/use.py"""
import os, re, runpy, sys
here = os.path.dirname(os.path.abspath(__file__)); root = os.path.join(here, "..", ".."); sys.path.insert(0, here)
import make
runpy.run_path(os.path.join(here, "make.py"), run_name="__main__")
mark, whole = make.outline(make.shape(12.5)), make.outline(make.shape(12.5, False))


def put(path, find, new):
    p = os.path.join(root, path); s = open(p).read(); t, n = re.subn(find, lambda _: new, s, count=1, flags=re.S); assert n == 1, path; open(p, "w").write(t)


put("crates/lamp-shelf/src/canvas.rs", r'pub const LAMP_MARK: &str = r#".*?"#;', 'pub const LAMP_MARK: &str = r#"<path fill="currentColor" fill-rule="evenodd" d="' + mark + '"/>"#;')
put("crates/lamp-app/src/icons.rs", r'"lamp" => \(F, 64\., r#".*?"#\)', '"lamp" => (F, 64., r#"<path fill-rule="evenodd" d="' + mark + '"/>"#)')
put("crates/lamp-app/src/icons.rs", r'"shade" => \(F, 64\., r#".*?"#\)', '"shade" => (F, 64., r#"<path fill-rule="evenodd" d="' + whole + '"/>"#)')
put("crates/lamp-spotify/src/browser.rs", r'(?<=<div>)<svg.*?</svg>', '<svg viewBox="0 0 64 64" fill="#f6f3ea" fill-rule="evenodd"><path d="' + mark + '"/></svg>')
