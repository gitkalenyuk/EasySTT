// X11 fallback for editors without an AT-SPI editable text interface.
// Work only with the active field. Never select another window, change the
// user's layout group, release their modifiers or borrow the clipboard.
#include "linux-private.h"
#include <X11/XKBlib.h>
#include <X11/extensions/XTest.h>

enum { CHUNK = 48, SLOTS = 24 };
typedef struct {
    KeyCode code;
    KeySym symbol;
} Slot;

static int unassigned(const KeySym *keys, int width) {
    for (int i = 0; i < width; ++i) {
        if (keys[i] != NoSymbol) return 0;
    }
    return 1;
}

// Reserve only completely unused, non-modifier keycodes. On a keyboard with
// no spare codes we can still use the characters already in the active group.
static int plan(Display *d, const char **at, KeyCode *codes, Slot *slots, int *used) {
    int first, last, width, n = 0, spare = 0;
    XkbStateRec state;
    if (XkbGetState(d, XkbUseCoreKbd, &state) != Success) return 0;
    XDisplayKeycodes(d, &first, &last);
    KeySym *map = XGetKeyboardMapping(d, first, last - first + 1, &width);
    if (!map) return 0;
    XModifierKeymap *mods = XGetModifierMapping(d);
    if (!mods) { XFree(map); return 0; }
    int modifier[256] = {0};
    for (int i = 0; i < 8 * mods->max_keypermod; ++i) modifier[mods->modifiermap[i]] = 1;
    XFreeModifiermap(mods);
    for (int k = first; k <= last && spare < SLOTS; ++k) {
        if (!modifier[k] && unassigned(map + (k - first) * width, width)) {
            slots[spare++].code = (KeyCode)k;
        }
    }
    XFree(map);
    while (n < CHUNK && **at) {
        gunichar c = g_utf8_get_char(*at);
        KeySym sym = gdk_unicode_to_keyval(c);
        if (!sym || sym == GDK_KEY_VoidSymbol) break;
        KeyCode code = 0;
        if (!(state.mods & LockMask)) {
            KeyCode known = XKeysymToKeycode(d, sym);
            if (known && !modifier[known] && XkbKeycodeToKeysym(d, known, state.group, 0) == sym)
                code = known;
        }
        if (!code) {
            int i = 0;
            while (i < *used && slots[i].symbol != sym) ++i;
            if (i == spare) break;
            if (i == *used) {
                slots[i].symbol = sym;
                ++*used;
            }
            code = slots[i].code;
        }
        codes[n++] = code;
        *at = g_utf8_next_char(*at);
    }
    return n;
}

// An X11 client translates keycodes asynchronously. Keep each symbol bound
// for the whole batch, including the time the target needs to read its events.
// A one-character mapping that disappears immediately can lose Unicode text.
static int deliver(Display *d, uint64_t dest, KeyCode *keys, int count,
                   const Slot *slots, int used) {
    int ok = 1, bound = 0;
    for (; bound < used; ++bound) {
        int width;
        KeyCode code = slots[bound].code;
        KeySym *old = XGetKeyboardMapping(d, code, 1, &width);
        int available = old && unassigned(old, width);
        if (old) XFree(old);
        if (!available) { ok = 0; break; }
        KeySym pair[] = {slots[bound].symbol, slots[bound].symbol};
        XChangeKeyboardMapping(d, code, 2, pair, 1);
    }
    if (bound) { XSync(d, False); g_usleep(16000); }
    for (int i = 0; ok && i < count; ++i) {
        if (!valid_text_field(dest)) { ok = 0; break; }
        int down = XTestFakeKeyEvent(d, keys[i], True, CurrentTime);
        int up = XTestFakeKeyEvent(d, keys[i], False, CurrentTime);
        XFlush(d);
        ok = down && up;
        g_usleep(3500);
    }
    if (bound) { XSync(d, False); g_usleep(80000); }
    for (int i = 0; i < bound; ++i) {
        // Do not overwrite an external keyboard configuration change.
        int width;
        KeySym *current = XGetKeyboardMapping(d, slots[i].code, 1, &width);
        int same = current && current[0] == slots[i].symbol;
        for (int j = 1; same && j < width; ++j)
            same = current[j] == NoSymbol || current[j] == slots[i].symbol;
        if (current) XFree(current);
        if (same) {
            KeySym empty[] = {NoSymbol, NoSymbol};
            XChangeKeyboardMapping(d, slots[i].code, 2, empty, 1);
        } else ok = 0;
    }
    XSync(d, False);
    return ok;
}

int x11_insert_text(Display *d, uint64_t dest, const char *text) {
    int event, error, major, minor;
    if (!d || !text || !*text || !XTestQueryExtension(d, &event, &error, &major, &minor))
        return 0;
    // Never simulate Return or other control keys in an unknown application.
    // Multiline output remains available in the recovery view.
    if (!g_utf8_validate(text, -1, NULL)) return 0;
    for (const char *p = text; *p; p = g_utf8_next_char(p)) {
        if (g_unichar_iscntrl(g_utf8_get_char(p))) return 0;
    }
    while (*text) {
        Slot slots[SLOTS] = {0};
        KeyCode keys[CHUNK];
        int used = 0;
        int n = plan(d, &text, keys, slots, &used);
        if (!n || !valid_text_field(dest) || !deliver(d, dest, keys, n, slots, used)) return 0;
    }
    return 1;
}
