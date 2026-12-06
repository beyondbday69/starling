#!/usr/bin/env python3
"""Amalgamate the Punchy engine's module tree into one self-contained file.

Why this exists
---------------
The bundle's `runtime` support module (see `mixins/punchy/horizon-mixin.toml`)
is mounted by the native-mod build as `crate::game::punchy`, inside
`crates/horizon-client/src/game.rs`. Support modules must be self-contained:
the build rejects a source that reaches other files through external `mod`
declarations, `#[path]` or `include!` (E_MODULE). The engine's canonical
source is a tree of ~550 files under `mixins/punchy/src/` (it mirrors the
Java packages, and `cargo test` runs against that tree), so this script
flattens the tree into `mixins/punchy/punchy_engine.rs` at build time:

    python3 tools/amalgamate.py

The generated file is a build artifact: do not edit it by hand. Edit the
tree under `src/`, then re-run this script.

What the transform does
-----------------------
Starting from `src/lib.rs`, every external module declaration

    pub mod foo;                     ->  pub mod foo { ...contents of foo.rs... }
    #[path = "x/y.rs"] pub mod foo;  ->  pub mod foo { ...contents of x/y.rs... }

is replaced, recursively, by an inline module block holding the child
file's (recursively transformed) contents, so the module tree in the
output mirrors the file tree exactly. Relative paths (`super::`,
`self::`, child names) therefore keep their meaning.

Three rewrites are applied to each file's own text (never inside string
or char literals — the scanner below lexes Rust well enough to know
where those are; comments are rewritten too, so doc comments that name
paths stay accurate):

1. `//!` (and `/*!`) inner doc comments become `//` (resp. `/*`): inner
   attributes are illegal inside a `mod { }` block, and the checker
   rejects them in a support-module source.
2. `crate::` at a path position becomes `crate::game::punchy::`: in the
   standalone crate `crate` is the engine itself; mounted, the engine
   is `crate::game::punchy` of `horizon_client`. (The engine has no
   game-crate references of its own — every `crate::` in the tree is a
   self-reference — so the rewrite is total. A `crate::` immediately
   preceded by an identifier character or `:` is not a path start and
   is left alone.)
3. A `use` (or `pub use`) whose first segment is one of the crate
   root's module names (`api`, `client`, `compat`, `config`,
   `platform`, derived from `lib.rs`) is made absolute the same way:
   `use client::x` -> `use crate::game::punchy::client::x`. Only lib.rs
   uses this form; the rewrite keeps it unambiguous at the mount point.

Anything the script cannot inline faithfully stops it with an error:
an unresolvable or ambiguous module file, a `#[path]` it cannot parse,
an `include!` anywhere in the tree, or a `#[macro_export]` (which would
hoist macros to the *game* crate's root when mounted). None of those
occur in the current tree.
"""

import re
import sys
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
BUNDLE_DIR = SCRIPT_DIR.parent
MIXIN_DIR = BUNDLE_DIR / "mixins" / "punchy"
SRC_DIR = MIXIN_DIR / "src"
ROOT_FILE = SRC_DIR / "lib.rs"
OUT_PATH = MIXIN_DIR / "punchy_engine.rs"

# Where the native-mod build mounts this module inside horizon_client:
# [[module]] file = "crates/horizon-client/src/game.rs", name = "punchy".
MOUNT = "crate::game::punchy"

HEADER = """\
// GENERATED FILE - do not edit by hand.
//
// This is the Punchy engine, amalgamated from the module tree under
// `mixins/punchy/src/` (the canonical source: it mirrors the Java
// packages and is what `cargo test` runs against) into the single
// self-contained file a support module must be. Regenerate with:
//
//     python3 tools/amalgamate.py
//
// The transform and its path rewrites are documented in that script.
"""

# ---------------------------------------------------------------------------
# A small Rust lexer: enough to know which spans of a file are string or
# char literals (never rewritten), which are comments, and which are code
# (module declarations are only recognised in code).
# ---------------------------------------------------------------------------

_IDENT_CHARS = set("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_")


def _raw_string_at(text, i):
    """If a raw string (r"...", r#"..."#, br#"..."#) starts at i, return
    (start, end) of the whole literal; else None."""
    n = len(text)
    j = i
    if text.startswith("br", j):
        j += 2
    elif text[j] == "r":
        j += 1
    else:
        return None
    hashes = 0
    while j < n and text[j] == "#":
        hashes += 1
        j += 1
    if j >= n or text[j] != '"':
        return None  # e.g. a raw identifier r#name, or just the letter r
    close = '"' + "#" * hashes
    k = text.find(close, j + 1)
    if k == -1:
        raise ValueError("unterminated raw string")
    return (i, k + len(close))


def lex_spans(text):
    """Return a list of (kind, start, end) for the non-code spans of text:
    kind is 'string', 'char', 'line_comment' or 'block_comment'."""
    spans = []
    i, n = 0, len(text)
    while i < n:
        c = text[i]
        two = text[i : i + 2]
        if two == "//":
            j = text.find("\n", i)
            j = n if j == -1 else j
            spans.append(("line_comment", i, j))
            i = j
            continue
        if two == "/*":
            depth = 1
            j = i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth += 1
                    j += 2
                elif text.startswith("*/", j):
                    depth -= 1
                    j += 2
                else:
                    j += 1
            if depth:
                raise ValueError("unterminated block comment")
            spans.append(("block_comment", i, j))
            i = j
            continue
        # String literals, with an optional b / r / br prefix. A prefix
        # letter only counts at a token boundary (not mid-identifier).
        if c == '"' or (
            c in "rb" and (i == 0 or text[i - 1] not in _IDENT_CHARS)
        ):
            raw = _raw_string_at(text, i) if c in "rb" else None
            if raw is not None:
                spans.append(("string", raw[0], raw[1]))
                i = raw[1]
                continue
            start = i
            if c == "b":  # byte string b"..."
                start = i + 1
                if start >= n or text[start] != '"':
                    i += 1
                    continue
            if text[start] == '"':
                j = start + 1
                while j < n:
                    if text[j] == "\\":
                        j += 2
                        continue
                    if text[j] == '"':
                        j += 1
                        break
                    j += 1
                else:
                    raise ValueError("unterminated string")
                spans.append(("string", i, j))
                i = j
                continue
            i += 1
            continue
        if c == "'":
            # Char literal or lifetime. (A byte char b'x' reaches here
            # too: its b stays code, the quoted part is lexed the same.)
            # Char: a backslash escape, or exactly one char (incl. a
            # multi-byte one) before the closing quote.
            start = i
            nxt = text[start + 1 : start + 2]
            if nxt == "\\":
                j = start + 1
                while j < n:
                    if text[j] == "\\":
                        j += 2
                        continue
                    if text[j] == "'":
                        j += 1
                        break
                    j += 1
                else:
                    raise ValueError("unterminated char literal")
                spans.append(("char", i, j))
                i = j
                continue
            if nxt and text[start + 1 + len(nxt) : start + 2 + len(nxt)] == "'":
                end = start + 2 + len(nxt)
                spans.append(("char", i, end))
                i = end
                continue
            i += 1  # a lifetime: plain code
            continue
        i += 1
    return spans


def code_mask(text, spans):
    """text with every string/char/comment span blanked to spaces
    (newlines preserved, offsets unchanged)."""
    chars = list(text)
    for _kind, s, e in spans:
        for k in range(s, e):
            if chars[k] != "\n":
                chars[k] = " "
    return "".join(chars)


# ---------------------------------------------------------------------------
# The per-file rewrites (applied to code and comments, never to literals).
# ---------------------------------------------------------------------------

_CRATE_RE = re.compile(r"(?<![A-Za-z0-9_:])crate::")
_USE_RE = None  # built once the root module names are known


def rewrite_segment(text, top_level_names):
    """Apply rewrites 1-3 to one self-contained slice of source."""
    global _USE_RE
    if _USE_RE is None:
        names = "|".join(sorted(top_level_names, key=len, reverse=True))
        _USE_RE = re.compile(r"(\buse\s+)(" + names + r")::")
    spans = lex_spans(text)
    out = []
    pos = 0

    def rewrite_code(chunk):
        chunk = _CRATE_RE.sub(MOUNT + "::", chunk)
        chunk = _USE_RE.sub(lambda m: m.group(1) + MOUNT + "::" + m.group(2) + "::", chunk)
        return chunk

    for kind, s, e in spans:
        out.append(rewrite_code(text[pos:s]))
        piece = text[s:e]
        if kind == "line_comment":
            if piece.startswith("//!"):
                piece = "//" + piece[3:]
            out.append(rewrite_code(piece))
        elif kind == "block_comment":
            if piece.startswith("/*!"):
                piece = "/*" + piece[3:]
            out.append(rewrite_code(piece))
        else:  # string / char literal: verbatim
            out.append(piece)
        pos = e
    out.append(rewrite_code(text[pos:]))
    return "".join(out)


# ---------------------------------------------------------------------------
# Module declarations.
# ---------------------------------------------------------------------------


class Decl:
    def __init__(self, start, end, name, path_attr, inline_span):
        self.start = start          # start of attributes/visibility in the source
        self.end = end              # end of ';' or of the inline block's '}'
        self.name = name
        self.path_attr = path_attr  # the #[path = "..."] value, or None
        self.inline_span = inline_span  # (inner_start, inner_end) for `mod x { }`


def _matching(text, open_pos, open_ch, close_ch):
    depth = 0
    for j in range(open_pos, len(text)):
        if text[j] == open_ch:
            depth += 1
        elif text[j] == close_ch:
            depth -= 1
            if depth == 0:
                return j
    raise ValueError(f"unbalanced {open_ch}{close_ch}")


def find_declarations(text, mask):
    """All module declarations at brace depth 0 of the (masked) source."""
    decls = []
    i, n = 0, len(mask)
    depth = 0
    while i < n:
        c = mask[i]
        if c == "{":
            depth += 1
            i += 1
            continue
        if c == "}":
            depth -= 1
            i += 1
            continue
        if depth == 0 and mask.startswith("mod", i) and (
            i == 0 or mask[i - 1] not in _IDENT_CHARS
        ):
            # Parse: mod <ident> (';' | '{')
            j = i + 3
            if j < n and mask[j] in _IDENT_CHARS:
                i += 1
                continue  # e.g. an identifier starting with "mod"
            while j < n and mask[j].isspace():
                j += 1
            name_start = j
            while j < n and mask[j] in _IDENT_CHARS:
                j += 1
            name = mask[name_start:j]
            if not name:
                raise ValueError("`mod` without a name")
            while j < n and mask[j].isspace():
                j += 1
            # Scan backwards for the declaration's start: first the
            # visibility (`pub`, `pub(crate)`, ...), then any attributes
            # stacked before it (Rust order: attributes, then visibility,
            # then `mod`).
            start = i
            k = i
            path_attr = None
            while k > 0 and mask[k - 1].isspace():
                k -= 1
            vis = re.search(r"pub(?:\s*\([^()]*\))?$", mask[:k])
            if vis:
                start = vis.start()
                k = start
            while True:
                while k > 0 and mask[k - 1].isspace():
                    k -= 1
                if k > 0 and mask[k - 1] == "]":
                    open_bracket = _matching_backward(mask, k - 1)
                    if open_bracket > 0 and mask[open_bracket - 1] == "#":
                        attr_text = text[open_bracket - 1 : k]
                        if re.match(r"#\[\s*path\s*=", attr_text):
                            m = re.match(
                                r'#\[\s*path\s*=\s*(r#*"(?:[^"]*)"|"(?:\\.|[^"\\])*")\s*\]\s*$',
                                attr_text,
                                re.S,
                            )
                            if not m:
                                raise ValueError(
                                    f"cannot parse #[path] attribute: {attr_text!r}"
                                )
                            lit = m.group(1)
                            if lit.startswith("r"):
                                path_attr = lit[lit.index('"') + 1 : lit.rindex('"')]
                            else:
                                path_attr = bytes(lit[1:-1], "utf-8").decode(
                                    "unicode_escape"
                                )
                        start = open_bracket - 1
                        k = start
                        continue
                break
            if mask[j] == ";":
                decls.append(Decl(start, j + 1, name, path_attr, None))
                i = j + 1
                continue
            if mask[j] == "{":
                close = _matching(mask, j, "{", "}")
                decls.append(Decl(start, close + 1, name, path_attr, (j + 1, close)))
                i = close + 1
                continue
            raise ValueError(f"`mod {name}` followed by {mask[j]!r}, expected ; or {{")
        i += 1
    return decls


def _matching_backward(mask, close_pos):
    depth = 0
    j = close_pos
    while j >= 0:
        if mask[j] == "]":
            depth += 1
        elif mask[j] == "[":
            depth -= 1
            if depth == 0:
                return j
        j -= 1
    raise ValueError("unbalanced []")


# ---------------------------------------------------------------------------
# The recursive inliner.
# ---------------------------------------------------------------------------

STATS = {"files": 0, "decls": 0}
TOP_LEVEL_NAMES = set()


def resolve_module(name, path_attr, mod_dir, path_dir, declaring):
    if path_attr is not None:
        for base in (path_dir, mod_dir):
            candidate = base / path_attr
            if candidate.is_file():
                return candidate
        raise ValueError(
            f"{declaring}: #[path = {path_attr!r}] for `mod {name}` "
            f"does not resolve under {path_dir} or {mod_dir}"
        )
    candidates = [mod_dir / f"{name}.rs", mod_dir / name / "mod.rs"]
    existing = [c for c in candidates if c.is_file()]
    if len(existing) != 1:
        raise ValueError(
            f"{declaring}: `mod {name}` resolves to "
            f"{[str(c) for c in existing] or 'nothing'} "
            f"(looked for {[str(c) for c in candidates]})"
        )
    return existing[0]


def child_dirs(file_path):
    """(mod_dir, path_dir) for the declarations inside a source file:
    `mod name;` resolves beside a mod.rs-style file, or under
    `<stem>/` for a plain file; `#[path]` is relative to the file's
    own directory."""
    if file_path.name in ("mod.rs", "lib.rs", "main.rs"):
        mod_dir = file_path.parent
    else:
        mod_dir = file_path.parent / file_path.stem
    return mod_dir, file_path.parent


def process_file(file_path):
    STATS["files"] += 1
    text = file_path.read_text(encoding="utf-8")
    mod_dir, path_dir = child_dirs(file_path)
    return process_text(text, mod_dir, path_dir, str(file_path))


def process_text(text, mod_dir, path_dir, declaring):
    mask = code_mask(text, lex_spans(text))
    if "include!" in mask:
        raise ValueError(f"{declaring}: contains include!, cannot inline")
    if "#[macro_export]" in mask:
        raise ValueError(
            f"{declaring}: contains #[macro_export], which would hoist "
            "macros to the game crate's root when mounted"
        )
    decls = find_declarations(text, mask)
    if declaring == str(ROOT_FILE):
        TOP_LEVEL_NAMES.update(d.name for d in decls)
    out = []
    pos = 0
    for decl in decls:
        out.append(rewrite_segment(text[pos : decl.start], TOP_LEVEL_NAMES))
        header = text[decl.start : decl.end]
        if decl.inline_span is not None:
            inner_start, inner_end = decl.inline_span
            head = header[: inner_start - decl.start]
            head = _strip_path_attr(head)
            inner = process_text(
                text[inner_start:inner_end],
                mod_dir / decl.name,
                mod_dir / decl.name,
                declaring + f" (inline mod {decl.name})",
            )
            out.append(head + "{" + inner + "}")
            STATS["decls"] += 1
        else:
            child = resolve_module(decl.name, decl.path_attr, mod_dir, path_dir, declaring)
            head = _strip_path_attr(header[: header.rindex(";")])
            body = process_file(child)
            out.append(head + " {\n" + body.rstrip("\n") + "\n}")
            STATS["decls"] += 1
        pos = decl.end
    out.append(rewrite_segment(text[pos:], TOP_LEVEL_NAMES))
    return "".join(out)


def _strip_path_attr(header):
    """Remove a #[path = "..."] attribute from a declaration header:
    after inlining, the child file no longer exists at that path."""
    return re.sub(r'#\[\s*path\s*=\s*(?:r#*"(?:[^"]*)"|"(?:\\.|[^"\\])*")\s*\]\s*', "", header)


def main():
    if not ROOT_FILE.is_file():
        print(f"error: {ROOT_FILE} not found", file=sys.stderr)
        return 1
    try:
        body = process_file(ROOT_FILE)
    except (ValueError, UnicodeDecodeError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    OUT_PATH.write_text(HEADER + body, encoding="utf-8")
    print(
        f"amalgamated {STATS['files']} files "
        f"({STATS['decls']} module declarations inlined) "
        f"-> {OUT_PATH.relative_to(BUNDLE_DIR)}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
