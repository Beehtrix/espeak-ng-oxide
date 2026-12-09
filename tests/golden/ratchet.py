"""Rules for rewriting a golden ceilings file."""
import json
import os


def release_binary(root, name):
    """Path of a release binary, where cargo puts it."""
    target = os.environ.get("CARGO_TARGET_DIR") or "target"
    return os.path.join(root, target, "release", name)


def raised(old, new, path=""):
    """The counts in new that are above the same key of old, as "path: old -> new"."""
    if isinstance(new, dict):
        old = old if isinstance(old, dict) else {}
        return [item for key, value in new.items() for item in raised(old.get(key), value, f"{path}/{key}")]
    return [f"{path.lstrip('/')}: {old} -> {new}"] if isinstance(old, int) and new > old else []


def write_ceilings(path, measured, allow_raise):
    """Writes measured to path and returns 0, or returns 1 when a count would rise without allow_raise."""
    old = {}
    if os.path.exists(path):
        with open(path, encoding="utf-8") as f:
            old = json.load(f)
    higher = raised(old, measured)
    if higher and not allow_raise:
        print("refusing to raise a ceiling (--allow-raise overrides):", *higher, sep="\n  ")
        return 1
    with open(path, "w", encoding="utf-8") as f:
        json.dump(measured, f, indent=2, sort_keys=True)
        f.write("\n")
    print("ceilings written")
    return 0
