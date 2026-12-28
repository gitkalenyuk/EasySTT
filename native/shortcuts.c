// Grab only the configured X11 chord. Wayland delegates registration to the
// global shortcuts portal. No clipboard paste, window switching or key logging.
#include "linux-private.h"
#include <X11/XKBlib.h>
#include <atspi/atspi.h>
#include <string.h>

static int shortcut_key,shortcut_mods,cancel_registered,pressed,local_state;
static Display *display;
static Window root_window;
static KeyCode main_code,esc_code;
static const unsigned int locks[4]={0,LockMask,Mod2Mask,LockMask|Mod2Mask};
static GDBusConnection *bus;
static gchar *session;
static guint portal_watch;
static int portal_mods,portal_key,portal_generation,portal_cancel;
static AtspiEventListener *focus_listener;
static AtspiAccessible *focused;
static int focus_suspended;
static uint64_t focus_epoch=3;
static const int special[]={
    [8]=XK_BackSpace,[9]=XK_Tab,[13]=XK_Return,[27]=XK_Escape,[32]=XK_space,
    [33]=XK_Page_Up,[34]=XK_Page_Down,[35]=XK_End,[36]=XK_Home,[37]=XK_Left,
    [38]=XK_Up,[39]=XK_Right,[40]=XK_Down,[45]=XK_Insert,[46]=XK_Delete,
    [186]=XK_semicolon,[187]=XK_equal,[188]=XK_comma,[189]=XK_minus,
    [190]=XK_period,[191]=XK_slash,[192]=XK_grave,[219]=XK_bracketleft,
    [220]=XK_backslash,[221]=XK_bracketright,[222]=XK_apostrophe
};
static KeySym symbol(int key){
    if(key>=65&&key<=90)return XK_a+key-65;
    if(key>=48&&key<=57)return XK_0+key-48;
    if(key>=96&&key<=105)return XK_KP_0+key-96;
    if(key>=112&&key<=135)return XK_F1+key-112;
    return key>0&&key<(int)G_N_ELEMENTS(special)?special[key]:0;
}
int vk_from_event(GdkEventKey *e){
    guint val=0;
    GdkKeymap *map=gdk_keymap_get_for_display(gdk_display_get_default());
    if(!gdk_keymap_translate_keyboard_state(map,e->hardware_keycode,0,0,&val,NULL,NULL,NULL))val=e->keyval;
    if(val==XK_ISO_Left_Tab)return 9;
    if(val==XK_KP_Enter)return 13;
    if(!val)return 0;
    val=gdk_keyval_to_lower(val);
    for(int i=1;i<=222;i++)if(symbol(i)==val)return i;
    return 0;
}
static unsigned int xmask(int mods){
    return ((mods&1)?Mod1Mask:0)|((mods&2)?ControlMask:0)|((mods&4)?ShiftMask:0)|((mods&8)?Mod4Mask:0);
}
static int mods_from(unsigned int state){
    return ((state&Mod1Mask)?1:0)|((state&ControlMask)?2:0)|((state&ShiftMask)?4:0)|((state&(Mod4Mask|GDK_SUPER_MASK))?8:0);
}
void local_modifiers(guint state){local_state=mods_from(state);}
int et_mods(void){
    if(!x11)return gtk_window_is_active(GTK_WINDOW(main_window))?local_state:0;
    XkbStateRec state;
    return XkbGetState(display,XkbUseCoreKbd,&state)==Success?mods_from(state.mods):0;
}
int et_key(int key){
    if(key==16)return (et_mods()&4)!=0;
    if(!x11)return 0;
    KeyCode code=key==27?esc_code:XKeysymToKeycode(display,symbol(key));
    if(!code)return 0;
    char keys[32];XQueryKeymap(display,keys);
    return !!(keys[code>>3]&(1<<(code&7)));
}
int et_held(int mods,int key){
    if(!x11)return pressed;
    return et_key(key)&&(et_mods()&mods)==mods;
}
static void ungrab(KeyCode code,unsigned int mods){
    if(!code)return;
    for(int i=0;i<4;i++) XUngrabKey(display,code,mods|locks[i],root_window);
    XFlush(display);
}
static int grab(KeyCode code,unsigned int mods){
    if(!code)return 0;
    GdkDisplay *g=gdk_display_get_default();
    gdk_x11_display_error_trap_push(g);
    for(int i=0;i<4;i++) XGrabKey(display,code,mods|locks[i],root_window,False,GrabModeAsync,GrabModeAsync);
    if(gdk_x11_display_error_trap_pop(g)){
        ungrab(code,mods);return 0;
    }
    return 1;
}
static GdkFilterReturn shortcut_filter(GdkXEvent *raw,GdkEvent *event,gpointer data){
    XEvent *x=raw;
    if(x->type!=KeyPress&&x->type!=KeyRelease)return GDK_FILTER_CONTINUE;
    XKeyEvent *key=&x->xkey;
    if(key->window!=root_window)return GDK_FILTER_CONTINUE;
    if(cancel_registered&&key->keycode==esc_code){
        if(x->type==KeyPress)emit_event(ET_HOTKEY,ET_CANCEL,0,0);
        return GDK_FILTER_REMOVE;
    }
    if(main_code&&key->keycode==main_code){
        if(x->type==KeyRelease)pressed=0;
        else if(!pressed && mods_from(key->state)==shortcut_mods){
            pressed=1; emit_event(ET_HOTKEY,ET_DICTATE,0,0);
        }
        return GDK_FILTER_REMOVE;
    }
    return GDK_FILTER_CONTINUE;
}

// Portal requests are asynchronous. Generation tokens suppress late approvals
// after a shortcut has changed. Only our own session is accepted.
#define SERVICE "org.freedesktop.portal.Desktop"
#define PATH "/org/freedesktop/portal/desktop"
#define API "org.freedesktop.portal.GlobalShortcuts"
typedef struct { guint subscription; int generation; int bind; } Request;
static void portal_close(void){
    portal_generation++;
    if(session){
        g_dbus_connection_call(bus,SERVICE,session,"org.freedesktop.portal.Session","Close",NULL,NULL,G_DBUS_CALL_FLAGS_NONE,-1,NULL,NULL,NULL);
        g_clear_pointer(&session,g_free);
    }
    pressed=0;
}
static void no_portal(void){
    if(!portal_cancel){portal_cancel=1;emit_event(ET_NO_SHORTCUT,0,0,0);}
}
static void portal_request(int bind);
static void response(GDBusConnection *conn,const gchar *sender,const gchar *path,
                     const gchar *iface,const gchar *name,GVariant *args,gpointer data){
    Request copy=*(Request*)data;
    g_dbus_connection_signal_unsubscribe(conn,copy.subscription);
    if(copy.generation!=portal_generation)return;
    guint32 code;GVariant *values;
    g_variant_get(args,"(u@a{sv})",&code,&values);
    if(code!=0)no_portal();
    else if(!copy.bind){
        const gchar *handle=NULL;
        if(g_variant_lookup(values,"session_handle","&s",&handle)&&g_variant_is_object_path(handle)){
            session=g_strdup(handle);
            portal_request(1);
        }else no_portal();
    }
    g_variant_unref(values);
}
static void portal_request(int bind){
    if(!bus){no_portal();return;}
    gchar *token=g_strdup_printf("easystt_%u_%d",g_random_int(),portal_generation);
    gchar *owner=g_strdup(g_dbus_connection_get_unique_name(bus)+1);
    g_strdelimit(owner,".",'_');
    gchar *path=g_strdup_printf(PATH "/request/%s/%s",owner,token);
    g_free(owner);
    GVariantBuilder opts;
    g_variant_builder_init(&opts,G_VARIANT_TYPE_VARDICT);
    g_variant_builder_add(&opts,"{sv}","handle_token",g_variant_new_string(token));
    GVariant *params;
    if(bind){
        const gchar *sym=gdk_keyval_name(symbol(portal_key));
        gchar *trigger=g_strdup_printf("%s%s%s%s%s",(portal_mods&2)?"CTRL+":"","" ,
            (portal_mods&1)?"ALT+":"",(portal_mods&4)?"SHIFT+":"",sym?sym:"space");
        if(portal_mods&8){
            gchar *tmp=g_strconcat("LOGO+",trigger,NULL);g_free(trigger);trigger=tmp;
        }
        GVariantBuilder defs,props;
        g_variant_builder_init(&defs,G_VARIANT_TYPE("a(sa{sv})"));
        g_variant_builder_init(&props,G_VARIANT_TYPE_VARDICT);
        g_variant_builder_add(&props,"{sv}","description",g_variant_new_string("EasySTT · Dictation"));
        g_variant_builder_add(&props,"{sv}","preferred_trigger",g_variant_new_string(trigger));
        g_variant_builder_add(&defs,"(sa{sv})","dictate",&props);
        params=g_variant_new("(oa(sa{sv})sa{sv})",session,&defs,"",&opts);
        g_free(trigger);
    }else{
        g_variant_builder_add(&opts,"{sv}","session_handle_token",g_variant_new_string(token));
        params=g_variant_new("(a{sv})",&opts);
    }
    Request *r=g_new0(Request,1);
    r->generation=portal_generation;r->bind=bind;
    r->subscription=g_dbus_connection_signal_subscribe(bus,SERVICE,
        "org.freedesktop.portal.Request","Response",path,NULL,G_DBUS_SIGNAL_FLAGS_NONE,response,r,g_free);
    GError *err=NULL;
    GVariant *result=g_dbus_connection_call_sync(bus,SERVICE,PATH,API,bind?"BindShortcuts":"CreateSession",params,
        G_VARIANT_TYPE("(o)"),G_DBUS_CALL_FLAGS_NONE,2500,NULL,&err);
    if(result)g_variant_unref(result);
    else {
        g_dbus_connection_signal_unsubscribe(bus,r->subscription);
        no_portal();
    }
    if(err)g_error_free(err);
    g_free(path);g_free(token);
}
static void shortcut_event(GDBusConnection* conn,const gchar *sender,const gchar *path,
                           const gchar *iface,const gchar *name,GVariant* args,gpointer data){
    if(!session||!shortcut_key||(!g_str_equal(name,"Activated")&&!g_str_equal(name,"Deactivated")))return;
    if(!g_variant_is_of_type(args,G_VARIANT_TYPE("(osta{sv})")))return;
    const char *s,*id;
    g_variant_get_child(args,0,"&o",&s);g_variant_get_child(args,1,"&s",&id);
    if(!g_str_equal(s,session)||!g_str_equal(id,"dictate"))return;
    if(g_str_equal(name,"Deactivated"))pressed=0;
    else if(!pressed){pressed=1;emit_event(ET_HOTKEY,ET_DICTATE,0,0);}
}
int et_bind(int mods,int key){
    if(x11){
        ungrab(main_code,xmask(shortcut_mods));
        main_code=0;pressed=0;
        if(key){
            KeyCode code=XKeysymToKeycode(display,symbol(key));
            if(!grab(code,xmask(mods)))return 0;
            main_code=code;
        }
    }else if(key&&(key!=portal_key||mods!=portal_mods)){
        portal_close();
        portal_cancel=0;portal_key=key;portal_mods=mods;
        portal_request(0);
    }
    if(!key)pressed=0;
    shortcut_key=key;shortcut_mods=mods;
    return 1;
}
void et_bind_escape(int enabled){
    if(!x11)return;
    if(cancel_registered)ungrab(esc_code,0);
    cancel_registered=enabled&&grab(esc_code,0);
}

// AT-SPI is used for editable controls only. Keep the identity of the focused
// object, never its contents. A focus event invalidates an in-flight delivery.
static void focus_changed(AtspiEvent *event,void *data){
    // GTK emits a transient loss of widget focus during our own passive
    // XGrabKey grab. Require that very same accessible to resume before
    // delivery. The X11 input window is still checked throughout the grab.
    if(event->detail1){
        if(event->source!=focused){
            g_set_object(&focused,event->source);
            focus_epoch++;
        }
        focus_suspended=0;
    }else if(!event->detail1&&event->source==focused){
        if(x11 && pressed)focus_suspended=1;
        else{
            g_clear_object(&focused);
            focus_suspended=0;
            focus_epoch++;
        }
    }
    g_boxed_free(ATSPI_TYPE_EVENT,event);
}
uintptr_t et_foreground(void){
    if(gtk_window_is_active(GTK_WINDOW(main_window)))return et_identifier();
    if(!x11)return focused?focus_epoch:0;
    Window id=None;int revert=0;
    XGetInputFocus(display,&id,&revert);
    if(id==None||id==PointerRoot||id==root_window)return 0;
    return (uintptr_t)id;
}
uint64_t et_destination(void){
    uintptr_t id=et_foreground();
    if(!id||id==et_identifier())return 0;
    return x11?((focus_epoch<<32)|(uint32_t)id):focus_epoch;
}
static int own_shortcut(int allowed){
    return x11 && pressed && allowed && allowed==shortcut_mods && et_held(allowed,shortcut_key);
}
static int insert_accessible(uint64_t dest,const char* text,int allowed){
    if(!focused)return 0;
    AtspiAccessible *obj=g_object_ref(focused);
    AtspiRole role=atspi_accessible_get_role(obj,NULL);
    if(role==ATSPI_ROLE_PASSWORD_TEXT||role==ATSPI_ROLE_TERMINAL){
        g_object_unref(obj);return -1;
    }
    AtspiStateSet *states=atspi_accessible_get_state_set(obj);
    // The passive X11 grab can suspend the focused state of the original
    // accessible. Only use it during our own held shortcut, with the same
    // X input window, focus epoch and editable object throughout the call.
    int ok=states&&atspi_state_set_contains(states,ATSPI_STATE_EDITABLE)
        &&(atspi_state_set_contains(states,ATSPI_STATE_FOCUSED)
            || (focus_suspended && own_shortcut(allowed)));
    if(states)g_object_unref(states);
    int result=0;
    if(ok){
        AtspiEditableText *ed=atspi_accessible_get_editable_text_iface(obj);
        AtspiText *at=atspi_accessible_get_text_iface(obj);
        if(ed&&at && atspi_text_get_n_selections(at,NULL)==0){
            int offset=atspi_text_get_caret_offset(at,NULL);
            if(offset>=0&&obj==focused&&dest==et_destination()&&!(et_mods()&~allowed)
                &&(!focus_suspended || own_shortcut(allowed))){
                GError *err=NULL;
                // AT-SPI takes a byte length but caret positions are in characters.
                gboolean inserted=atspi_editable_text_insert_text(ed,offset,text,(int)strlen(text),&err);
                if(err){g_error_free(err);result=-1;}
                else if(inserted){
                    if(dest==et_destination())atspi_text_set_caret_offset(at,offset+(int)g_utf8_strlen(text,-1),NULL);
                    result=1;
                }
            }
        }
        if(ed)g_object_unref(ed);
        if(at)g_object_unref(at);
    }
    g_object_unref(obj);
    return result;
}
int valid_text_field(uint64_t dest){
    return dest && !focus_suspended && et_destination()==dest && !et_mods();
}
int et_type(uint64_t dest,const char* text,int allowed){
    if(!dest||et_destination()!=dest)return 0;
    if((et_mods()&~allowed)||(focus_suspended&&!own_shortcut(allowed)))return -1;
    int inserted=insert_accessible(dest,text,allowed);
    if(inserted){
        if(g_getenv("EASYSTT_UI_TEST"))g_printerr("AT-SPI insertion: %d\n",inserted);
        return inserted>0;
    }
    if(!x11)return 0;
    // XTest would send shortcuts to the wrong receiver during a passive
    // grab. Buffer until release if this field has no AT-SPI support.
    if(allowed||pressed||et_mods()||focus_suspended)return -1;
    if(!valid_text_field(dest))return 0;
    if(g_getenv("EASYSTT_UI_TEST"))g_printerr("Using X11 fallback\n");
    return x11_insert_text(display,dest,text);
}
void shortcut_init(void){
    if(x11){
        display=GDK_DISPLAY_XDISPLAY(gdk_display_get_default());
        root_window=DefaultRootWindow(display);
        esc_code=XKeysymToKeycode(display,XK_Escape);
        Bool supported=False;XkbSetDetectableAutoRepeat(display,True,&supported);
        gdk_window_add_filter(NULL,shortcut_filter,NULL);
    }else{
        bus=g_bus_get_sync(G_BUS_TYPE_SESSION,NULL,NULL);
        if(bus)portal_watch=g_dbus_connection_signal_subscribe(bus,SERVICE,API,NULL,PATH,NULL,G_DBUS_SIGNAL_FLAGS_NONE,shortcut_event,NULL,NULL);
    }
    if(!g_getenv("NO_AT_BRIDGE") && atspi_init()==0){
        atspi_set_timeout(400,1000);
        focus_listener=atspi_event_listener_new(focus_changed,NULL,NULL);
        atspi_event_listener_register(focus_listener,"object:state-changed:focused",NULL);
    }
}
void shortcut_close(void){
    if(x11){
        gdk_window_remove_filter(NULL,shortcut_filter,NULL);
    }else{
        portal_close();
        if(bus){g_dbus_connection_signal_unsubscribe(bus,portal_watch);g_object_unref(bus);}
    }
    if(focus_listener){
        atspi_event_listener_deregister(focus_listener,"object:state-changed:focused",NULL);
        g_object_unref(focus_listener);
        g_clear_object(&focused);
        atspi_exit();
    }
}
