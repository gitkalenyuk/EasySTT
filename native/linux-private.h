#pragma once
#include "easy.h"
#include <gtk/gtk.h>
#include <gdk/gdkx.h>
#include <X11/Xlib.h>
#include <X11/keysym.h>
extern ETEmit emit_event;
extern GtkWidget *main_window;
extern int x11;
void shortcut_init(void);
void shortcut_close(void);
int vk_from_event(GdkEventKey *event);
void local_modifiers(guint state);
void stop_tracking(void);
