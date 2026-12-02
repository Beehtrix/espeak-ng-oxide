"""Inputs for parity.py: seeded random rows, known cases and timing shapes.

A row is a dict with `lang`, `args` (CLI options) and `text`. A library row adds
`ssml`, `punct` and `events`, as probe.c reads them.
"""
import random

LANGS = ("en en-us de fr-fr es it pt pl ru uk cs sk nl sv da nb fi et hu ro tr el ja cmn yue ko vi th "
         "hi bn ta ar fa he ka hy sq hr sr bg lt lv ca eu cy ga is id ms sw am ur mt mr ne si my").split()
WORDS = ["a", "b", "z", "word", "Hello", "the", "IV", "I", "Dr", "etc", "x", "abc", "12", "3", "1.5", "2024",
         "10:30", "ab12", "дом", "привет", "Straße", "ça", "niño", "żółw", "日本", "中文", "你好", "한국",
         "việt", "สวัสดี", "नमस्ते", "বাংলা", "தமிழ்", "مرحبا", "سلام", "שלום", "გამარჯობა", "բարեւ",
         "ελλάδα", "ﬁ", "A", "OK", "USA", "e.g", "km", "%", "$", "&", "*", "#", "@", "+", "=", "~", "/", "\\"]
MARKS = [".", ",", ";", ":", "!", "?", "...", "…", ". . .", "?!", "!.", ".,", "-", "--", "—", "–", "'", "\"",
         "，", "。", "！", "？", "；", "：", "、", "‥", "।", "॥", "؟", "،", "؛", "·", "¿", "¡"]
OPEN = ["(", "[", "{", "<", "«", "“", "„", "‘", "‚", "（", "［", "｛", "「", "『", "【", "〈", "《", "〔"]
CLOSE = [")", "]", "}", ">", "»", "”", "’", "）", "］", "｝", "」", "』", "】", "〉", "》", "〕", "`", "´"]
SPACE = [" ", " ", " ", "\t", "\n", "\n\n", "\n\n", "\n \n", "\n\t\n", "\n\n\n", "\r\n\r\n", " ", " \n\n",
         "\n \n", "​", "​\n\n", "　", "　\n\n", " ", " ", "\f", "\v", " ",
         " ", "\u0085", "\n\n "]
COMMANDS = ["\x01B", "\x01B ", "\x01B, ", "\x01B.,; ", "\x01B.", "\x01B! ", "\x01B，。 ", "\x01B() ", "\x011B ",
            "\x010B ", "\x0150S", "\x01200S ", "\x01+5P", "\x0170A", "\x011Y", "\x013F", "\x012T",
            "\x01B…\n\n", "\x01"]
LONG_LIST = ".,;:!?-()[]{}<>'\"/\\|@#$%^&*_+=~`.,;:!?-()[]{}<>'\"/\\|@#"
CLI_PUNCT = [None] * 8 + ["--punct", "--punct=.", "--punct=.,", "--punct=，", "--punct=。、", "--punct=()",
                          "--punct=…", "--punct=?!", "--punct=）", "--punct=;:", "--punct=-", "--punct=\"'",
                          "--punct=，)", "--punct=" + LONG_LIST]
LIB_PUNCT = ["-", "-", "-", "*", ".", ".,", "，", "。、", "()", "…", "）", "，)", "?!", "-"]
NUMERIC_OPTIONS = (("-s", 80, 450), ("-p", 0, 99), ("-P", 0, 99), ("-g", 0, 20), ("-k", 0, 25),
                   ("-l", 1, 30), ("-a", 0, 200))
SSML_BITS = ["<break/>", "<break time=\"300ms\"/>", "<s>x.</s>", "<p>y</p>", "",
             "<say-as interpret-as=\"characters\">ab</say-as>", "<voice xml:lang=\"de\">Haus.\n\n)</voice>",
             "<emphasis>z</emphasis>", "<prosody rate=\"slow\">q</prosody>"]
PIECES = ((0.32, WORDS), (0.52, MARKS), (0.75, SPACE), (0.83, OPEN), (0.93, CLOSE), (1.0, COMMANDS))
HEADS = ["a", "IV.", "b.", "Dr."]
BREAKS = ["\n\n", ".\n\n", ")\n\n", "  \n\n"]
TAILS = ["\n\n", "\n\n)", ")\n\n", "»\n\n", "）\n\n", ".\n\n", "\n\n.", "…\n\n", " \n\n", "\n\nz"]

# (name, lang, CLI options, text). Still differed from C at the issue #10 recheck.
KNOWN_CLI = [
    ("closing-quote-blank-line", "en", ["--punct=,"], "a!»\n\n«"),
    ("closing-quote-blank-line-brackets", "en", ["--punct=()"], "Anna!»\n\n'"),
    ("dot-command-before-last-letter-i", "cmn", [], "\x01B. i."),
    ("dot-command-before-last-letter-x", "cmn", [], "\x01B. x."),
    ("dot-after-blank-line", "en", ["--punct=."], "car \n\n . nova"),
    ("trailing-blank-line", "en", [], "hello world\n\n"),
    ("next-line-alone-with-list", "ru", ["--punct=."], "\x85"),
    ("trailing-line-after-dot-command", "th", [], "\n\n\x01B.»"),
    ("trailing-line-wide-list", "sr", ["--punct=。、"], "\x01P，!>"),
    ("pause-after-dot-command", "sv", [], "d॥\x01B ."),
]
# (name, lang, ssml, punct, text), each run in all four event modes.
KNOWN_LIB = [
    ("lib-fullwidth-comma-list", "en", "0", "，", "a，)\n\n"),
    ("lib-fullwidth-stop-list", "en", "0", "。", "a，)\n\n"),
    ("lib-closer-no-list", "en", "0", "-", "a，)\n\n"),
    ("lib-closer-then-word", "en", "0", "，", "a，)\n\nb"),
    ("lib-list-command", "en", "0", "-", "a\x01B, \n\nz"),
    ("lib-fullwidth-question", "en", "0", "-", "？ \n\nb"),
    ("lib-polish-ellipsis", "pl", "0", "-", "a...`\n\n)"),
    ("lib-dot-command-mid-text", "en", "0", ".", "a!\n\n. b \x01B! c"),
    ("lib-paragraph-position", "en", "0", "-", "hello world\n\n"),
    ("lib-next-line-alone", "pt", "0", "…", "\x85"),
    ("lib-pause-after-dot-command", "ar", "0", "-", "ี؛\x01B\n."),
    ("lib-dot-command-wide-list", "en-us", "0", "，)", "d、\n；\x01B"),
]
# (name, lang, CLI options, repeated unit); each is timed at two sizes.
SHAPES = [
    ("a-blank", "en", [], "a\n\n"), ("dot-dash", "en", [], ".-"), ("roman-dash", "en", [], "IV.-\n\n"),
    ("number-dash", "en", [], "1.-"), ("dot-blank", "en", [], ".\n\n"), ("dash-blank", "en", [], "-\n\n"),
    ("close-blank", "en", [], ")\n\n"), ("open-blank", "en", [], "(\n\n"), ("guillemet-blank", "en", [], "»\n\n"),
    ("ja-close-blank", "ja", [], "）\n\n"), ("ellipsis", "en", [], "… "), ("word-ellipsis", "en", [], "word… "),
    ("dot-list", "en", ["--punct=."], "a.\n\n"), ("wide-list", "en", ["--punct=，"], "a)\n\n"),
    ("dot-command", "en", [], "\x01B. "), ("quotes", "en", [], "' \" "), ("quotes-list", "en", ["--punct=\"'"], "' \" "),
    ("blank-run", "en", [], " \n"), ("de-roman", "de", [], "IV.-\n\n"),
]


def piece(rng):
    draw = rng.random()
    return rng.choice(next(pool for limit, pool in PIECES if draw < limit))


def random_text(rng):
    text = "".join(piece(rng) for _ in range(rng.randint(1, 14)))
    if rng.random() < 0.3:
        text = rng.choice(HEADS) + rng.choice(BREAKS) + text
    if rng.random() < 0.25:
        text += rng.choice(TAILS)
    return text.replace("\0", "")


def as_ssml(rng, text):
    if rng.random() < 0.8:
        text = text.replace("&", "&amp;").replace("<", "&lt;")
    parts = [text, rng.choice(SSML_BITS), rng.choice(WORDS)]
    rng.shuffle(parts)
    return "<speak>" + "".join(parts) + "</speak>"


def random_options(rng):
    punct = rng.choice(CLI_PUNCT)
    args = [punct] if punct else []
    for option, low, high in NUMERIC_OPTIONS:
        if rng.random() < 0.08:
            args += [option, str(rng.randint(low, high))]
    if rng.random() < 0.1:
        args.append("-z")
    return args


def cli_row(rng, langs):
    lang = rng.choice(langs)
    args = random_options(rng)
    text = random_text(rng)
    if rng.random() < 0.12:
        args.append("-m")
        text = as_ssml(rng, text)
    return {"lang": lang, "args": args, "text": text}


def lib_row(rng, langs):
    row = cli_row(rng, langs)
    ssml = "1" if "-m" in row["args"] else "0"
    return {**row, "args": [], "ssml": ssml, "punct": rng.choice(LIB_PUNCT), "events": rng.choice("0123")}


def cli_rows(seed, count, langs):
    rng = random.Random(f"cli-{seed}")
    return [cli_row(rng, langs) for _ in range(count)]


def lib_rows(seed, count, langs):
    rng = random.Random(f"lib-{seed}")
    return [lib_row(rng, langs) for _ in range(count)]


def known_cli_rows():
    return [{"name": n, "lang": lang, "args": args, "text": text} for n, lang, args, text in KNOWN_CLI]


def known_lib_rows():
    return [{"name": f"{n}/events{e}", "lang": lang, "args": [], "ssml": ssml, "punct": punct, "events": e, "text": text}
            for n, lang, ssml, punct, text in KNOWN_LIB for e in "0123"]
