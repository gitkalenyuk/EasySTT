// GTK is the Linux host for the shared Rust-rendered interface.
#include "linux-private.h"
#include <libayatana-appindicator/app-indicator.h>
#include <libsecret/secret.h>
#include <gtk-layer-shell.h>
#include <sys/random.h>
#include <math.h>
#include <string.h>
#include <unistd.h>
#include <errno.h>

ETEmit emit_event;
GtkWidget *main_window;
int x11;
static GApplication *application;
static GtkWidget *root,*view,*hud,*transcript,*editor,*tray_menu;
static GtkStatusIcon *legacy_icon;
static AppIndicator *indicator;
static gchar *icon_file;
static guint clock_id;
static double scale=1;
static int hand=-1;
static gboolean layered;
static cairo_surface_t *frame,*wave;
static GtkCssProvider *text_style;

static uintptr_t self_id(void) {return 1;}
uintptr_t et_identifier(void){return self_id();}
static void open_app(void){emit_event(ET_OPEN,0,0,0);}
static void toggle_app(void){emit_event(ET_TOGGLE,0,0,0);}
static gboolean close_app(GtkWidget *w,GdkEvent *ev,gpointer user){
    emit_event(ET_CLOSE,0,0,0);return TRUE;
}
static gboolean tick(gpointer data){emit_event(ET_TICK,0,0,0);return G_SOURCE_CONTINUE;}
void et_timer(int ms){
    if(clock_id)g_source_remove(clock_id);
    clock_id=ms?g_timeout_add(ms,tick,NULL):0;
}
static gboolean motion(GtkWidget *w,GdkEventMotion *e,gpointer ctx) {
    emit_event(ET_MOUSE,(int)(e->x/scale),(int)(e->y/scale),0);return TRUE;
}
static gboolean click(GtkWidget *w,GdkEventButton *e,gpointer ctx) {
    if(e->button!=1)return FALSE;
    emit_event(ET_MOUSE,(int)(e->x/scale),(int)(e->y/scale),1);return TRUE;
}
static gboolean wheel(GtkWidget *w,GdkEventScroll *e,gpointer ctx){
    int d=e->direction==GDK_SCROLL_UP?120:e->direction==GDK_SCROLL_DOWN?-120:(int)(-e->delta_y*120.);
    if(d)emit_event(ET_WHEEL,d,0,0);
    return TRUE;
}
static gboolean key(GtkWidget *w,GdkEventKey *e,gpointer ctx){
    int code=vk_from_event(e);
    local_modifiers(e->state);
    if(e->type==GDK_KEY_RELEASE)return FALSE;
    if(code==115 && (e->state&GDK_MOD1_MASK))return FALSE;
    if(editor && code!=27)return FALSE;
    if(code)emit_event(ET_KEY,code,0,0);
    gunichar c=gdk_keyval_to_unicode(e->keyval);
    if(c>=32 && !(e->state&(GDK_CONTROL_MASK|GDK_MOD1_MASK|GDK_SUPER_MASK)))emit_event(ET_CHAR,c,0,0);
    return code!=0 || c!=0;
}
static gboolean blur(GtkWidget *w,GdkEventFocus *e,gpointer ctx){
    local_modifiers(0);
    emit_event(ET_BLUR,0,0,0);return FALSE;
}
static void update_theme(GObject *o,GParamSpec *s,gpointer ctx){emit_event(ET_THEME,0,0,0);}
static void update_scale(GObject *o,GParamSpec *s,gpointer ctx){emit_event(ET_RESIZE,0,0,0);}
static void surface(cairo_surface_t **dest,const uint8_t *pixels,int w,int h){
    if(*dest && (cairo_image_surface_get_width(*dest)!=w||cairo_image_surface_get_height(*dest)!=h)){
        cairo_surface_destroy(*dest); *dest=NULL;
    }
    if(!*dest)*dest=cairo_image_surface_create(CAIRO_FORMAT_ARGB32,w,h);
    if(cairo_surface_status(*dest)!=CAIRO_STATUS_SUCCESS)return;
    cairo_surface_flush(*dest);
    memcpy(cairo_image_surface_get_data(*dest),pixels,(size_t)w*h*4);
    cairo_surface_mark_dirty(*dest);
}
static gboolean paint(GtkWidget *w,cairo_t *cr,gpointer ctx){
    cairo_surface_t *s=w==hud?wave:frame;
    cairo_set_operator(cr,CAIRO_OPERATOR_SOURCE);
    if(s){
        cairo_scale(cr,(double)gtk_widget_get_allocated_width(w)/cairo_image_surface_get_width(s),
                       (double)gtk_widget_get_allocated_height(w)/cairo_image_surface_get_height(s));
        cairo_set_source_surface(cr,s,0,0);
    }else cairo_set_source_rgba(cr,0,0,0,0);
    cairo_paint(cr);
    return TRUE;
}
double et_scale(void){return scale*gtk_widget_get_scale_factor(view);}
void et_frame(const uint8_t* pixels,int w,int h){
    surface(&frame,pixels,w,h);gtk_widget_queue_draw(view);
}
void et_text(const char* text,int dark){
    if(transcript){gtk_widget_destroy(transcript);transcript=NULL;editor=NULL;}
    if(!text)return;
    transcript=gtk_scrolled_window_new(NULL,NULL);
    gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(transcript),GTK_POLICY_NEVER,GTK_POLICY_AUTOMATIC);
    gtk_widget_set_size_request(transcript,(int)(644*scale),(int)(305*scale));
    editor=gtk_text_view_new();
    gtk_text_view_set_editable(GTK_TEXT_VIEW(editor),FALSE);
    gtk_text_view_set_wrap_mode(GTK_TEXT_VIEW(editor),GTK_WRAP_WORD_CHAR);
    GtkTextBuffer *buf=gtk_text_view_get_buffer(GTK_TEXT_VIEW(editor));
    gtk_text_buffer_set_text(buf,text,-1);
    GtkTextIter start;
    gtk_text_buffer_get_start_iter(buf,&start);
    gtk_text_buffer_place_cursor(buf,&start);
    char css[300];
    g_snprintf(css,sizeof(css),"textview, textview text {color:%s;background:%s;font-size:%dpx;} textview text selection {background:#6245df;color:#fff;}",dark?"#f0f0fb":"#1b1e33",dark?"#1c1f2e":"#fff",(int)(17*scale));
    if(!text_style)text_style=gtk_css_provider_new();
    gtk_css_provider_load_from_data(text_style,css,-1,NULL);
    gtk_style_context_add_provider(gtk_widget_get_style_context(editor),GTK_STYLE_PROVIDER(text_style),GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
    gtk_container_add(GTK_CONTAINER(transcript),editor);
    gtk_fixed_put(GTK_FIXED(root),transcript,(int)(138*scale),(int)(159*scale));
    gtk_widget_show_all(transcript);
}
void et_scroll(int lines){
    if(!transcript)return;
    GtkAdjustment* a=gtk_scrolled_window_get_vadjustment(GTK_SCROLLED_WINDOW(transcript));
    gtk_adjustment_set_value(a,gtk_adjustment_get_value(a)+lines*21*scale);
}
void et_pointer(int on){
    GdkWindow* win=gtk_widget_get_window(view);
    if(!win || hand==on)return;
    hand=on;
    GdkCursor* c=gdk_cursor_new_from_name(gdk_window_get_display(win),on?"pointer":"default");
    gdk_window_set_cursor(win,c);
    if(c)g_object_unref(c);
}
static void choose_menu(GtkMenuItem *item,gpointer index){
    emit_event(ET_MENU,GPOINTER_TO_INT(index),0,0);
}
static void popup_tray(GtkStatusIcon *icon,guint button,guint time,gpointer ctx){
    if(tray_menu)gtk_menu_popup(GTK_MENU(tray_menu),NULL,NULL,gtk_status_icon_position_menu,icon,button,time);
}
static GtkWidget *menu_items[12];
void et_menu(const char* const* names,int n){
    if(!tray_menu)tray_menu=g_object_ref_sink(gtk_menu_new());
    for(int i=0;i<n&&i<12;i++){
        if(!menu_items[i]){
            GtkWidget *item=*names[i]?gtk_menu_item_new_with_label(names[i]):gtk_separator_menu_item_new();
            menu_items[i]=item;
            if(*names[i])g_signal_connect(item,"activate",G_CALLBACK(choose_menu),GINT_TO_POINTER(i));
            gtk_menu_shell_append(GTK_MENU_SHELL(tray_menu),item);
        }else if(*names[i])gtk_menu_item_set_label(GTK_MENU_ITEM(menu_items[i]),names[i]);
    }
    gtk_widget_show_all(tray_menu);
    if(indicator&&app_indicator_get_menu(indicator)==NULL){
        app_indicator_set_menu(indicator,GTK_MENU(tray_menu));
        app_indicator_set_status(indicator,APP_INDICATOR_STATUS_ACTIVE);
    }
}
void et_tooltip(const char* label){
    if(legacy_icon)gtk_status_icon_set_tooltip_text(legacy_icon,label);
    if(indicator)app_indicator_set_title(indicator,label);
}
void et_notice(const char* text){
    // GNotification carries status messages only, never a transcript.
    if(!application||!g_application_get_is_registered(application))return;
    GNotification* n=g_notification_new("EasySTT");
    g_notification_set_body(n,text);
    g_application_send_notification(application,"notice",n);
    g_object_unref(n);
}
int et_confirm(const char *text){
    GtkWidget* d=gtk_message_dialog_new(GTK_WINDOW(main_window),GTK_DIALOG_MODAL,GTK_MESSAGE_QUESTION,GTK_BUTTONS_YES_NO,"%s",text);
    gtk_dialog_set_default_response(GTK_DIALOG(d),GTK_RESPONSE_NO);
    int response=gtk_dialog_run(GTK_DIALOG(d));
    gtk_widget_destroy(d);
    return response==GTK_RESPONSE_YES;
}
static void choose_option(GtkButton *choice,gpointer d){
    gtk_dialog_response(GTK_DIALOG(d),GPOINTER_TO_INT(g_object_get_data(G_OBJECT(choice),"response")));
}
int et_popup(const char *const *labels,const int *checked,int n){
    GtkWidget *d=gtk_dialog_new_with_buttons("EasySTT",GTK_WINDOW(main_window),
        GTK_DIALOG_MODAL|GTK_DIALOG_DESTROY_WITH_PARENT,NULL,NULL);
    gtk_window_set_resizable(GTK_WINDOW(d),FALSE);
    GtkWidget *box=gtk_dialog_get_content_area(GTK_DIALOG(d));
    GtkWidget *scroller=gtk_scrolled_window_new(NULL,NULL);
    gtk_widget_set_size_request(scroller,395,MIN(n*48+16,410));
    gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(scroller),GTK_POLICY_NEVER,GTK_POLICY_AUTOMATIC);
    GtkWidget *items=gtk_box_new(GTK_ORIENTATION_VERTICAL,4);
    gtk_container_set_border_width(GTK_CONTAINER(items),8);
    gtk_container_add(GTK_CONTAINER(scroller),items);
    gtk_box_pack_start(GTK_BOX(box),scroller,TRUE,TRUE,0);
    for(int i=0;i<n;i++){
        gchar* name=g_strdup_printf("%s  %s",checked[i]?"✓":"  ",labels[i]);
        GtkWidget* choice=gtk_button_new_with_label(name);
        g_free(name);
        GtkWidget *label=gtk_bin_get_child(GTK_BIN(choice));
        gtk_label_set_xalign(GTK_LABEL(label),0);
        gtk_label_set_ellipsize(GTK_LABEL(label),PANGO_ELLIPSIZE_END);
        gtk_widget_set_tooltip_text(choice,labels[i]);
        gtk_widget_set_size_request(choice,355,42);
        gtk_box_pack_start(GTK_BOX(items),choice,FALSE,FALSE,0);
        g_object_set_data(G_OBJECT(choice),"response",GINT_TO_POINTER(i+1));
        g_signal_connect(choice,"clicked",G_CALLBACK(choose_option),d);
    }
    gtk_widget_show_all(d);
    int response=gtk_dialog_run(GTK_DIALOG(d));
    gtk_widget_destroy(d);
    return response>0?response-1:-1;
}
void et_theme(int dark){(void)dark;}
int et_dark(void){
    gboolean dark=FALSE;
    char *theme=NULL;
    g_object_get(gtk_settings_get_default(),"gtk-application-prefer-dark-theme",&dark,"gtk-theme-name",&theme,NULL);
    if(theme){gchar *lower=g_ascii_strdown(theme,-1);dark=dark||strstr(lower,"dark");g_free(lower);g_free(theme);}
    return dark;
}
int et_copy(const char* text){
    GtkClipboard *cb=gtk_clipboard_get(GDK_SELECTION_CLIPBOARD);
    if(!cb)return 0;
    gtk_clipboard_set_text(cb,text,-1);
    gtk_clipboard_set_can_store(cb,NULL,0);
    return 1;
}
int et_mic_permission(void){return 1;}
void et_access(void){}
void et_open(const char* target){
    if(!g_strcmp0(target,"ms-settings:privacy-microphone")){
        if(g_find_program_in_path("gnome-control-center"))
            g_spawn_command_line_async("gnome-control-center sound",NULL);
        else if(g_find_program_in_path("pavucontrol"))g_spawn_command_line_async("pavucontrol",NULL);
        else et_notice("Check your audio input device in System Settings.");
    } else if(g_str_has_prefix(target,"https://")) gtk_show_uri_on_window(GTK_WINDOW(main_window),target,GDK_CURRENT_TIME,NULL);
}

static GdkMonitor* active_monitor(uintptr_t target,int pos,int *px,int *py){
    GdkDisplay* display=gdk_display_get_default();
    GdkSeat* seat=gdk_display_get_default_seat(display);
    GdkDevice* mouse=seat?gdk_seat_get_pointer(seat):NULL;
    *px=*py=0;
    if(mouse)gdk_device_get_position(mouse,NULL,px,py);
    int x=*px,y=*py;
    if(x11 && target>1 && pos!=3){
        Display* dpy=GDK_DISPLAY_XDISPLAY(display);
        Window win=(Window)target,child;
        XWindowAttributes attr;
        gdk_x11_display_error_trap_push(display);
        if(XGetWindowAttributes(dpy,win,&attr))XTranslateCoordinates(dpy,win,DefaultRootWindow(dpy),
            attr.width/2,attr.height/2,&x,&y,&child);
        gdk_x11_display_error_trap_pop_ignored(display);
        int factor=MAX(1,gtk_widget_get_scale_factor(view));x/=factor;y/=factor;
    }
    GdkMonitor *m=gdk_display_get_monitor_at_point(display,x,y);
    return m?m:gdk_display_get_monitor(display,0);
}
double et_hud_scale(uintptr_t target,int pos){
    int x,y;
    GdkMonitor* m=active_monitor(target,pos,&x,&y);
    return m?gdk_monitor_get_scale_factor(m):1.;
}
static int hud_position=-1;
static GdkMonitor *hud_monitor;
void et_hud(const uint8_t* pixels,int w,int h,uintptr_t target,int pos,int alpha){
    int x,y;
    GdkMonitor* m=active_monitor(target,pos,&x,&y);
    if(!m)return;
    GdkRectangle area;
    gdk_monitor_get_workarea(m,&area);
    surface(&wave,pixels,w,h);
    if(layered){
        if(pos!=hud_position || m!=hud_monitor){
            gtk_layer_set_monitor(GTK_WINDOW(hud),m);
            gtk_layer_set_anchor(GTK_WINDOW(hud),GTK_LAYER_SHELL_EDGE_TOP,pos==1);
            gtk_layer_set_anchor(GTK_WINDOW(hud),GTK_LAYER_SHELL_EDGE_BOTTOM,pos!=1);
            gtk_layer_set_anchor(GTK_WINDOW(hud),GTK_LAYER_SHELL_EDGE_RIGHT,pos==2);
            hud_position=pos;hud_monitor=m;
        }
    } else if (x11){
        int left=area.x+(area.width-260)/2,top=area.y+area.height-100;
        if(pos==1)top=area.y;
        else if(pos==2)left=area.x+area.width-276;
        else if(pos==3){left=x-130;top=y+16;}
        gtk_window_move(GTK_WINDOW(hud),CLAMP(left,area.x,area.x+area.width-260),
                        CLAMP(top,area.y,area.y+area.height-100));
    }
    gtk_widget_set_opacity(hud,(double)alpha/255.);
    if(!gtk_widget_get_visible(hud))gtk_widget_show(hud);
    gtk_widget_queue_draw(hud);
}
void et_hud_hide(void){gtk_widget_hide(hud);}
static void hud_realized(GtkWidget *w,gpointer data){
    cairo_region_t *empty=cairo_region_create();
    gtk_widget_input_shape_combine_region(w,empty);
    cairo_region_destroy(empty);
}
void et_show(int show){
    if(show){gtk_widget_show_all(main_window);gtk_window_present(GTK_WINDOW(main_window));}
    else gtk_widget_hide(main_window);
}
int et_visible(void){
    if(!gtk_widget_get_visible(main_window))return 0;
    GdkWindow* win=gtk_widget_get_window(main_window);
    return win && !(gdk_window_get_state(win)&GDK_WINDOW_STATE_ICONIFIED);
}
int et_can_hide(void){
    return indicator || (legacy_icon && gtk_status_icon_is_embedded(legacy_icon));
}
static int has_watcher(void){
    GDBusConnection *bus=g_application_get_dbus_connection(application);
    if(!bus)return 0;
    GVariant *v=g_dbus_connection_call_sync(bus,"org.freedesktop.DBus","/org/freedesktop/DBus",
        "org.freedesktop.DBus","NameHasOwner",g_variant_new("(s)","org.kde.StatusNotifierWatcher"),
        G_VARIANT_TYPE("(b)"),G_DBUS_CALL_FLAGS_NONE,1000,NULL,NULL);
    gboolean ok=FALSE;
    if(v){g_variant_get(v,"(b)",&ok);g_variant_unref(v);}
    return ok;
}
int et_startup(int change){
    gchar *dir=g_build_filename(g_get_user_config_dir(),"autostart",NULL);
    gchar *path=g_build_filename(dir,"io.github.gitkalenyuk.EasySTT.desktop",NULL);
    int ok=0;
    if(change<0)ok=g_file_test(path,G_FILE_TEST_IS_REGULAR);
    else if(!change)ok=(unlink(path)==0||errno==ENOENT);
    else if(g_mkdir_with_parents(dir,0700)==0){
        gchar *exe=g_file_read_link("/proc/self/exe",NULL);
        if(exe && g_path_is_absolute(exe) && !strpbrk(exe,"\r\n")){
            GString *cmd=g_string_new("\"");
            for(const char *p=exe;*p;p++){
                if(strchr("\"$\\\x60",*p))g_string_append_c(cmd,'\\');
                if(*p=='%')g_string_append_c(cmd,'%');
                g_string_append_c(cmd,*p);
            }
            g_string_append_c(cmd,'"');
            GKeyFile* file=g_key_file_new();
            g_key_file_set_string(file,"Desktop Entry","Type","Application");
            g_key_file_set_string(file,"Desktop Entry","Name","EasySTT");
            g_key_file_set_string(file,"Desktop Entry","Exec",cmd->str);
            ok=g_key_file_save_to_file(file,path,NULL);
            g_key_file_unref(file);g_string_free(cmd,TRUE);
        }
        g_free(exe);
    }
    g_free(dir);g_free(path);return ok;
}
static const SecretSchema history_schema={
   .name="io.github.gitkalenyuk.EasySTT.History",.flags=SECRET_SCHEMA_NONE,
   .attributes={{"account",SECRET_SCHEMA_ATTRIBUTE_STRING},{NULL,0}}
};
int et_history_key(uint8_t *key,int create){
    GError *error=NULL;
    char *value=secret_password_lookup_sync(&history_schema,NULL,&error,"account","local",NULL);
    if(error){g_error_free(error);return 0;}
    if(value){
        gsize length=0;
        guchar* decoded=g_base64_decode(value,&length);
        if(length==32)memcpy(key,decoded,32);
        if(decoded){explicit_bzero(decoded,length);g_free(decoded);}
        secret_password_free(value);
        return length==32;
    }
    if(!create||getrandom(key,32,0)!=32)return 0;
    gchar* encoded=g_base64_encode(key,32);
    int ok=secret_password_store_sync(&history_schema,SECRET_COLLECTION_DEFAULT,"EasySTT · Local history",
        encoded,NULL,&error,"account","local",NULL);
    if(error)g_error_free(error);
    explicit_bzero(encoded,strlen(encoded));g_free(encoded);return ok;
}

int et_init(ETEmit emit,int toggle,const char* dir,const unsigned char* icon,size_t length){
    emit_event=emit;
    g_set_prgname("easystt");
    g_set_application_name("EasySTT");
    if(!gtk_init_check(NULL,NULL))return -1;
    application=g_application_new("io.github.gitkalenyuk.EasySTT",G_APPLICATION_FLAGS_NONE);
    g_signal_connect_swapped(application,"activate",G_CALLBACK(open_app),NULL);
    GSimpleAction *act=g_simple_action_new("toggle",NULL);
    g_signal_connect_swapped(act,"activate",G_CALLBACK(toggle_app),NULL);
    g_action_map_add_action(G_ACTION_MAP(application),G_ACTION(act));g_object_unref(act);
    GError* error=NULL;
    if(!g_application_register(application,NULL,&error)){
        if(error)g_error_free(error);
        return -1;
    }
    if(g_application_get_is_remote(application)){
        if(toggle)g_action_group_activate_action(G_ACTION_GROUP(application),"toggle",NULL);
        else g_application_activate(application);
        GDBusConnection *bus=g_application_get_dbus_connection(application);
        if(bus)g_dbus_connection_flush_sync(bus,NULL,NULL);
        g_object_unref(application);return 0;
    }
    g_application_hold(application);
    GdkDisplay* display=gdk_display_get_default();
    x11=GDK_IS_X11_DISPLAY(display);
    GdkMonitor* m=gdk_display_get_primary_monitor(display);
    if(!m)m=gdk_display_get_monitor(display,0);
    if(m){
        GdkRectangle area;
        gdk_monitor_get_workarea(m,&area);
        scale=MAX(.5,MIN(1.,MIN((area.width-22.)/920.,(area.height-70.)/622.)));
    }
    icon_file=g_build_filename(dir,"easystt.png",NULL);
    if(!g_file_test(icon_file,G_FILE_TEST_EXISTS))
        g_file_set_contents(icon_file,(const char*)icon,length,NULL);
    main_window=gtk_window_new(GTK_WINDOW_TOPLEVEL);
    gtk_window_set_title(GTK_WINDOW(main_window),"EasySTT");
    gtk_window_set_icon_from_file(GTK_WINDOW(main_window),icon_file,NULL);
    gtk_window_set_position(GTK_WINDOW(main_window),GTK_WIN_POS_CENTER);
    gtk_window_set_resizable(GTK_WINDOW(main_window),FALSE);
    root=gtk_fixed_new();
    view=gtk_drawing_area_new();
    gtk_widget_set_size_request(view,(int)(920*scale+.5),(int)(622*scale+.5));
    gtk_fixed_put(GTK_FIXED(root),view,0,0);
    gtk_container_add(GTK_CONTAINER(main_window),root);
    gtk_widget_add_events(view,GDK_POINTER_MOTION_MASK|GDK_BUTTON_PRESS_MASK|GDK_BUTTON_RELEASE_MASK|GDK_SCROLL_MASK|GDK_SMOOTH_SCROLL_MASK);
    g_signal_connect(view,"draw",G_CALLBACK(paint),NULL);
    g_signal_connect(view,"button-release-event",G_CALLBACK(click),NULL);
    g_signal_connect(view,"motion-notify-event",G_CALLBACK(motion),NULL);
    g_signal_connect(view,"scroll-event",G_CALLBACK(wheel),NULL);
    g_signal_connect(main_window,"delete-event",G_CALLBACK(close_app),NULL);
    g_signal_connect(main_window,"key-press-event",G_CALLBACK(key),NULL);
    g_signal_connect(main_window,"key-release-event",G_CALLBACK(key),NULL);
    g_signal_connect(main_window,"focus-out-event",G_CALLBACK(blur),NULL);
    g_signal_connect(view,"notify::scale-factor",G_CALLBACK(update_scale),NULL);
    g_signal_connect(gtk_settings_get_default(),"notify::gtk-theme-name",G_CALLBACK(update_theme),NULL);
    layered=!x11&&gtk_layer_is_supported();
    hud=gtk_window_new(x11?GTK_WINDOW_POPUP:GTK_WINDOW_TOPLEVEL);
    gtk_window_set_decorated(GTK_WINDOW(hud),FALSE);
    gtk_window_set_skip_taskbar_hint(GTK_WINDOW(hud),TRUE);
    gtk_window_set_skip_pager_hint(GTK_WINDOW(hud),TRUE);
    gtk_window_set_accept_focus(GTK_WINDOW(hud),FALSE);
    gtk_window_set_focus_on_map(GTK_WINDOW(hud),FALSE);
    gtk_window_set_keep_above(GTK_WINDOW(hud),TRUE);
    gtk_widget_set_app_paintable(hud,TRUE);
    GdkVisual *rgba=gdk_screen_get_rgba_visual(gtk_widget_get_screen(hud));
    if(rgba)gtk_widget_set_visual(hud,rgba);
    gtk_widget_set_size_request(hud,260,100);
    if(layered){
        gtk_layer_init_for_window(GTK_WINDOW(hud));
        gtk_layer_set_layer(GTK_WINDOW(hud),GTK_LAYER_SHELL_LAYER_OVERLAY);
        gtk_layer_set_keyboard_mode(GTK_WINDOW(hud),GTK_LAYER_SHELL_KEYBOARD_MODE_NONE);
        gtk_layer_set_namespace(GTK_WINDOW(hud),"easystt");
    }
    g_signal_connect(hud,"draw",G_CALLBACK(paint),NULL);
    g_signal_connect(hud,"realize",G_CALLBACK(hud_realized),NULL);
    if(has_watcher())indicator=app_indicator_new("io.github.gitkalenyuk.EasySTT",icon_file,APP_INDICATOR_CATEGORY_APPLICATION_STATUS);
    if(!indicator && x11){
        legacy_icon=gtk_status_icon_new_from_file(icon_file);
        g_signal_connect_swapped(legacy_icon,"activate",G_CALLBACK(open_app),NULL);
        g_signal_connect(legacy_icon,"popup-menu",G_CALLBACK(popup_tray),NULL);
        gtk_status_icon_set_visible(legacy_icon,TRUE);
    }
    shortcut_init();
    if(toggle)toggle_app();
    return 1;
}
void et_dispatch(void){g_main_context_iteration(NULL,TRUE);}
void et_cleanup(void){
    et_timer(0);shortcut_close();
    if(indicator){app_indicator_set_status(indicator,APP_INDICATOR_STATUS_PASSIVE);g_object_unref(indicator);}
    if(legacy_icon){gtk_status_icon_set_visible(legacy_icon,FALSE);g_object_unref(legacy_icon);}
    if(tray_menu)g_object_unref(tray_menu);
    if(text_style)g_object_unref(text_style);
    gtk_widget_destroy(hud);
    gtk_widget_destroy(main_window);
    if(frame)cairo_surface_destroy(frame);
    if(wave)cairo_surface_destroy(wave);
    g_free(icon_file);
    g_application_release(application);
    g_object_unref(application);
}
