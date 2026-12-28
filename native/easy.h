// Narrow platform interface for the Rust desktop controller.
// Every C string and every frame is borrowed only for the duration of a call.
#pragma once
#include <stddef.h>
#include <stdint.h>
typedef void (*ETEmit)(int,int,int,int);
enum {
    ET_OPEN=1, ET_CLOSE, ET_TICK, ET_MENU, ET_HOTKEY, ET_KEY, ET_CHAR,
    ET_BLUR, ET_MOUSE, ET_WHEEL, ET_THEME, ET_QUIT, ET_RESIZE, ET_TOGGLE,
    ET_NO_SHORTCUT
};
enum { ET_DICTATE=1, ET_CANCEL=2 };
int et_init(ETEmit emit, int toggle, const char* data, const unsigned char *icon, size_t length);
void et_cleanup(void);
void et_dispatch(void);
uintptr_t et_identifier(void);
void et_show(int show);
int et_visible(void);
int et_can_hide(void);
void et_timer(int ms);
double et_scale(void);
void et_frame(const uint8_t* bgra,int width,int height);
void et_text(const char* transcript,int dark);
void et_scroll(int lines);
void et_pointer(int hand);
void et_menu(const char* const* names,int n);
void et_tooltip(const char* label);
void et_notice(const char* text);
int et_popup(const char* const* names, const int* checked, int n);
int et_confirm(const char* question);
void et_theme(int dark);
int et_dark(void);
double et_hud_scale(uintptr_t target,int pos);
void et_hud(const uint8_t* bgra,int width,int height,uintptr_t target,int pos,int alpha);
void et_hud_hide(void);
int et_bind(int mods,int key);
void et_bind_escape(int enabled);
int et_key(int key);
int et_mods(void);
int et_held(int mods,int key);
uintptr_t et_foreground(void);
uint64_t et_destination(void);
// 1 sent, 0 failed (never retry), -1 wait for shortcut release.
int et_type(uint64_t destination, const char* text, int allowed_modifiers);
int et_copy(const char* text);
void et_open(const char* target);
int et_startup(int change);
int et_mic_permission(void);
void et_access(void);
int et_history_key(uint8_t *key, int create);
