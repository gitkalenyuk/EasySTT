// An isolated GTK destination for the Linux GitHub Actions acceptance check.
// The only input is the synthetic public speech fixture on a private Xvfb server.
#include <gtk/gtk.h>
static void changed(GtkEditable *e,gpointer data){
    gchar *s=gtk_editable_get_chars(e,0,-1);
    g_file_set_contents("fixture-typed.txt",s,-1,NULL);
    g_free(s);
}
int main(int argc,char **argv){
    gtk_init(&argc,&argv);
    GtkWidget *w=gtk_window_new(GTK_WINDOW_TOPLEVEL);
    gtk_window_set_title(GTK_WINDOW(w),"EasySTT fixture field");
    GtkWidget *field=gtk_entry_new();
    gtk_container_add(GTK_CONTAINER(w),field);
    gtk_window_set_default_size(GTK_WINDOW(w),700,100);
    gtk_widget_show_all(w);
    gtk_widget_grab_focus(field);
    g_signal_connect(field,"changed",G_CALLBACK(changed),NULL);
    GtkClipboard *cb=gtk_clipboard_get(GDK_SELECTION_CLIPBOARD);
    gtk_clipboard_set_text(cb,"easystt-original-clipboard-42",-1);
    gtk_main();
}
