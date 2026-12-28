// AppKit and Carbon bindings for EasySTT. Rust renders both surfaces, owns
// preferences and drives the state machine from the main thread.
#import <Cocoa/Cocoa.h>
#import <Carbon/Carbon.h>
#import <AVFoundation/AVFoundation.h>
#import <ApplicationServices/ApplicationServices.h>
#import <Security/Security.h>
#include "easy.h"
#include <unistd.h>

static ETEmit emit_event;
static NSWindow *settings;
static NSPanel *panel;
static NSStatusItem *status_item;
static NSMenu *status_menu;
static NSScrollView *scroll_view;
static NSDate *deadline;
static int interval_ms;
static CGFloat ui_scale=1.;
static NSCursor *cursor;
static NSScreen *recording_screen;
static NSString *const bundle_id=@"io.github.gitkalenyuk.EasySTT";
static NSString *string(const char *text){
    return text?[NSString stringWithUTF8String:text]:@"";
}
static const int codes[128]={
    [kVK_ANSI_A]='A',[kVK_ANSI_B]='B',[kVK_ANSI_C]='C',[kVK_ANSI_D]='D',
    [kVK_ANSI_E]='E',[kVK_ANSI_F]='F',[kVK_ANSI_G]='G',[kVK_ANSI_H]='H',
    [kVK_ANSI_I]='I',[kVK_ANSI_J]='J',[kVK_ANSI_K]='K',[kVK_ANSI_L]='L',
    [kVK_ANSI_M]='M',[kVK_ANSI_N]='N',[kVK_ANSI_O]='O',[kVK_ANSI_P]='P',
    [kVK_ANSI_Q]='Q',[kVK_ANSI_R]='R',[kVK_ANSI_S]='S',[kVK_ANSI_T]='T',
    [kVK_ANSI_U]='U',[kVK_ANSI_V]='V',[kVK_ANSI_W]='W',[kVK_ANSI_X]='X',
    [kVK_ANSI_Y]='Y',[kVK_ANSI_Z]='Z',
    [kVK_ANSI_0]='0',[kVK_ANSI_1]='1',[kVK_ANSI_2]='2',[kVK_ANSI_3]='3',
    [kVK_ANSI_4]='4',[kVK_ANSI_5]='5',[kVK_ANSI_6]='6',[kVK_ANSI_7]='7',
    [kVK_ANSI_8]='8',[kVK_ANSI_9]='9',
    [kVK_ANSI_Keypad0]=96,[kVK_ANSI_Keypad1]=97,[kVK_ANSI_Keypad2]=98,
    [kVK_ANSI_Keypad3]=99,[kVK_ANSI_Keypad4]=100,[kVK_ANSI_Keypad5]=101,
    [kVK_ANSI_Keypad6]=102,[kVK_ANSI_Keypad7]=103,[kVK_ANSI_Keypad8]=104,[kVK_ANSI_Keypad9]=105,
    [kVK_Delete]=8,[kVK_Tab]=9,[kVK_Return]=13,[kVK_Escape]=27,[kVK_Space]=32,
    [kVK_PageUp]=33,[kVK_PageDown]=34,[kVK_End]=35,[kVK_Home]=36,[kVK_LeftArrow]=37,
    [kVK_UpArrow]=38,[kVK_RightArrow]=39,[kVK_DownArrow]=40,[kVK_Help]=45,[kVK_ForwardDelete]=46,
    [kVK_F1]=112,[kVK_F2]=113,[kVK_F3]=114,[kVK_F4]=115,[kVK_F5]=116,[kVK_F6]=117,
    [kVK_F7]=118,[kVK_F8]=119,[kVK_F9]=120,[kVK_F10]=121,[kVK_F11]=122,[kVK_F12]=123,
    [kVK_F13]=124,[kVK_F14]=125,[kVK_F15]=126,[kVK_F16]=127,[kVK_F17]=128,[kVK_F18]=129,
    [kVK_F19]=130,[kVK_F20]=131,[kVK_ANSI_Semicolon]=186,[kVK_ANSI_Equal]=187,
    [kVK_ANSI_Comma]=188,[kVK_ANSI_Minus]=189,[kVK_ANSI_Period]=190,[kVK_ANSI_Slash]=191,
    [kVK_ANSI_Grave]=192,[kVK_ANSI_LeftBracket]=219,[kVK_ANSI_Backslash]=220,
    [kVK_ANSI_RightBracket]=221,[kVK_ANSI_Quote]=222
};

@interface ETCanvas:NSView
@property(strong) NSImage *frameImage;
@property(strong) NSTrackingArea *tracking;
@end
static ETCanvas *canvas,*hud;
@implementation ETCanvas
-(BOOL)isFlipped{return YES;}
-(BOOL)acceptsFirstResponder{return self==canvas;}
-(void)drawRect:(NSRect)dirty{
    [self.frameImage drawInRect:self.bounds fromRect:NSZeroRect operation:NSCompositingOperationCopy
                      fraction:1 respectFlipped:YES hints:nil];
}
-(void)updateTrackingAreas{
    if(self.tracking)[self removeTrackingArea:self.tracking];
    if(self==canvas){
        self.tracking=[[NSTrackingArea alloc]initWithRect:NSZeroRect
           options:NSTrackingMouseMoved|NSTrackingActiveInKeyWindow|NSTrackingInVisibleRect
           owner:self userInfo:nil];
        [self addTrackingArea:self.tracking];
    }
    [super updateTrackingAreas];
}
-(void)pointer:(NSEvent*)e clicked:(int)clicked{
    NSPoint p=[self convertPoint:e.locationInWindow fromView:nil];
    emit_event(ET_MOUSE,(int)(p.x/ui_scale),(int)(p.y/ui_scale),clicked);
}
-(void)mouseMoved:(NSEvent*)e{[self pointer:e clicked:0];}
-(void)mouseDown:(NSEvent*)e{[self.window makeFirstResponder:self];}
-(void)mouseUp:(NSEvent*)e{[self pointer:e clicked:1];}
-(void)scrollWheel:(NSEvent*)e{
    if(fabs(e.scrollingDeltaY)>0.2 && !e.momentumPhase)
        emit_event(ET_WHEEL,e.scrollingDeltaY>0?120:-120,0,0);
}
-(void)keyDown:(NSEvent*)e{
    if(e.isARepeat)return;
    int key=e.keyCode<128?codes[e.keyCode]:0;
    if(key)emit_event(ET_KEY,key,0,0);
    if(!(e.modifierFlags&(NSEventModifierFlagCommand|NSEventModifierFlagControl|NSEventModifierFlagOption|NSEventModifierFlagFunction))){
        NSString *chars=e.characters;
        for(NSUInteger i=0;i<chars.length;i++){
            unichar cp=[chars characterAtIndex:i];
            if(cp>=32 && cp!=127 && (cp<0xf700||cp>0xf8ff))emit_event(ET_CHAR,cp,0,0);
        }
    }
}
@end

@interface ETWindow:NSWindow
@end
@implementation ETWindow
-(void)sendEvent:(NSEvent*)event{
    if(scroll_view && event.type==NSEventTypeKeyDown && event.keyCode==kVK_Escape){
        emit_event(ET_KEY,27,0,0);return;
    }
    [super sendEvent:event];
}
@end
@interface ETDelegate:NSObject <NSWindowDelegate,NSApplicationDelegate>
@property NSInteger selected;
@end
static ETDelegate *delegate;
@implementation ETDelegate
-(BOOL)windowShouldClose:(id)sender{emit_event(ET_CLOSE,0,0,0);return NO;}
-(void)windowDidResignKey:(NSNotification*)n{emit_event(ET_BLUR,0,0,0);}
-(void)windowDidChangeBackingProperties:(NSNotification*)n{emit_event(ET_RESIZE,0,0,0);}
-(void)windowDidDeminiaturize:(NSNotification*)n{emit_event(ET_RESIZE,0,0,0);}
-(BOOL)applicationShouldHandleReopen:(NSApplication*)app hasVisibleWindows:(BOOL)flag{
    emit_event(ET_OPEN,0,0,0);return NO;
}
-(NSApplicationTerminateReply)applicationShouldTerminate:(NSApplication*)app{
    emit_event(ET_QUIT,0,0,0);return NSTerminateCancel;
}
-(void)statusClicked:(id)sender{
    NSEvent *event=NSApp.currentEvent;
    if(event.type==NSEventTypeRightMouseUp||(event.modifierFlags&NSEventModifierFlagControl)){
        [status_menu popUpMenuPositioningItem:nil atLocation:NSMakePoint(0,status_item.button.bounds.size.height) inView:status_item.button];
    }else{emit_event(ET_OPEN,0,0,0);}
}
-(void)menuItem:(NSMenuItem*)item{emit_event(ET_MENU,(int)item.tag,0,0);}
-(void)selectOption:(NSMenuItem*)item{self.selected=item.tag;}
-(void)openSettings:(id)sender{emit_event(ET_OPEN,0,0,0);}
-(void)quit:(id)sender{emit_event(ET_QUIT,0,0,0);}
-(void)themeChanged:(NSNotification*)n{emit_event(ET_THEME,0,0,0);}
-(void)otherInstance:(NSNotification*)n{
    if([n.object isEqualToString:@"toggle"])emit_event(ET_TOGGLE,0,0,0);
    else emit_event(ET_OPEN,0,0,0);
}
@end

static void update(ETCanvas *v,const uint8_t* pixels,int w,int h){
    CFDataRef bytes=CFDataCreate(kCFAllocatorDefault,pixels,(CFIndex)w*h*4);
    CGDataProviderRef data=CGDataProviderCreateWithCFData(bytes);
    CGColorSpaceRef space=CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGImageRef image=CGImageCreate(w,h,8,32,w*4,space,kCGBitmapByteOrder32Little|kCGImageAlphaPremultipliedFirst,
                                   data,NULL,false,kCGRenderingIntentDefault);
    if(image){
        v.frameImage=[[NSImage alloc]initWithCGImage:image size:v.bounds.size];
        [v setNeedsDisplay:YES];
        CGImageRelease(image);
    }
    CGColorSpaceRelease(space);CGDataProviderRelease(data);CFRelease(bytes);
}
void et_frame(const uint8_t* bgra,int width,int height){@autoreleasepool{update(canvas,bgra,width,height);}}
void et_pointer(int hand){@autoreleasepool{
    NSCursor *next=hand?[NSCursor pointingHandCursor]:[NSCursor arrowCursor];
    if(next!=cursor){cursor=next;[next set];}
}}
void et_text(const char* transcript,int dark){@autoreleasepool{
    [scroll_view removeFromSuperview];scroll_view=nil;
    [settings makeFirstResponder:canvas];
    if(!transcript)return;
    scroll_view=[[NSScrollView alloc]initWithFrame:NSMakeRect(138*ui_scale,159*ui_scale,644*ui_scale,305*ui_scale)];
    scroll_view.hasVerticalScroller=YES;scroll_view.autohidesScrollers=YES;
    NSSize size=scroll_view.contentSize;
    NSTextView *text=[[NSTextView alloc]initWithFrame:NSMakeRect(0,0,size.width,size.height)];
    text.editable=NO;text.selectable=YES;text.richText=NO;
    text.font=[NSFont systemFontOfSize:17*ui_scale];
    text.minSize=size;text.maxSize=NSMakeSize(CGFLOAT_MAX,CGFLOAT_MAX);
    text.verticallyResizable=YES;text.horizontallyResizable=NO;
    text.autoresizingMask=NSViewWidthSizable;
    text.textContainer.containerSize=NSMakeSize(size.width,CGFLOAT_MAX);
    text.textContainer.widthTracksTextView=YES;
    text.backgroundColor=dark?[NSColor colorWithSRGBRed:0.11 green:0.12 blue:0.18 alpha:1.]:NSColor.whiteColor;
    text.textColor=dark?NSColor.whiteColor:NSColor.blackColor;
    text.string=string(transcript);
    scroll_view.documentView=text;
    [canvas addSubview:scroll_view];
    [settings makeFirstResponder:text];
    [text scrollRangeToVisible:NSMakeRange(0,0)];
}}
void et_scroll(int lines){@autoreleasepool{
    if(!scroll_view)return;
    NSPoint at=scroll_view.contentView.bounds.origin;
    at.y+=lines*21*ui_scale;
    [scroll_view.documentView scrollPoint:at];
}}

static NSMenu* menu(const char*const* names,const int* checked,int count,SEL action){
    NSMenu *m=[NSMenu new];
    m.autoenablesItems=NO;
    for(int i=0;i<count;i++){
        if(names[i][0]==0){[m addItem:NSMenuItem.separatorItem];continue;}
        NSMenuItem *item=[[NSMenuItem alloc]initWithTitle:string(names[i]) action:action keyEquivalent:@""];
        item.tag=i;item.target=delegate;item.enabled=YES;
        if(checked&&checked[i])item.state=NSControlStateValueOn;
        [m addItem:item];
    }
    return m;
}
int et_popup(const char*const* names,const int* checked,int count){@autoreleasepool{
    delegate.selected=-1;
    NSMenu *m=menu(names,checked,count,@selector(selectOption:));
    NSPoint location=[canvas convertPoint:settings.mouseLocationOutsideOfEventStream fromView:nil];
    if(!NSPointInRect(location,canvas.bounds))location=NSMakePoint(460*ui_scale,311*ui_scale);
    [m popUpMenuPositioningItem:nil atLocation:location inView:canvas];
    return (int)delegate.selected;
}}
void et_menu(const char*const* names,int count){@autoreleasepool{
    status_menu=menu(names,NULL,count,@selector(menuItem:));
}}
int et_confirm(const char* prompt){@autoreleasepool{
    NSAlert *alert=[NSAlert new];
    alert.messageText=@"EasySTT";
    alert.informativeText=string(prompt);
    // Put the safe action first, including on Return.
    NSString *s=string(prompt);
    BOOL ru=[s containsString:@"Удал"]||[s containsString:@"Откл"];
    BOOL uk=[s containsString:@"Видал"]||[s containsString:@"Вимк"];
    [alert addButtonWithTitle:uk?@"Скасувати":ru?@"Отмена":@"Cancel"];
    [alert addButtonWithTitle:uk?@"Підтвердити":ru?@"Подтвердить":@"Confirm"];
    return [alert runModal]==NSAlertSecondButtonReturn;
}}
void et_tooltip(const char* label){@autoreleasepool{status_item.button.toolTip=string(label);}}
void et_notice(const char* label){@autoreleasepool{
    status_item.button.title=@" !";
    status_item.button.toolTip=string(label);
}}
void et_theme(int dark){@autoreleasepool{
    settings.appearance=[NSAppearance appearanceNamed:dark?NSAppearanceNameDarkAqua:NSAppearanceNameAqua];
}}
int et_dark(void){@autoreleasepool{
    return [[NSApp.effectiveAppearance bestMatchFromAppearancesWithNames:@[NSAppearanceNameAqua,NSAppearanceNameDarkAqua]]
             isEqualToString:NSAppearanceNameDarkAqua];
}}
int et_copy(const char* text){@autoreleasepool{
    NSPasteboard* pb=NSPasteboard.generalPasteboard;
    [pb clearContents];
    return [pb setString:string(text) forType:NSPasteboardTypeString];
}}
int et_startup(int change){@autoreleasepool{
    NSURL *agents=[NSURL fileURLWithPath:[NSHomeDirectory() stringByAppendingPathComponent:@"Library/LaunchAgents"] isDirectory:YES];
    NSURL *url=[agents URLByAppendingPathComponent:[bundle_id stringByAppendingString:@".plist"]];
    NSFileManager *fm=NSFileManager.defaultManager;
    BOOL exists=[fm fileExistsAtPath:url.path];
    if(change<0)return exists;
    if(!change)return !exists||[fm removeItemAtURL:url error:nil];
    NSString* path=NSBundle.mainBundle.executablePath;
    if(!path || ![path isAbsolutePath] || [path containsString:@"/AppTranslocation/"] || [path hasPrefix:@"/Volumes/"])return 0;
    if(![fm createDirectoryAtURL:agents withIntermediateDirectories:YES attributes:nil error:nil])return 0;
    NSDictionary *list=@{@"Label":bundle_id,@"ProgramArguments":@[path],@"RunAtLoad":@YES};
    return [list writeToURL:url atomically:YES];
}}
void et_open(const char* target){@autoreleasepool{
    NSString* name=string(target);
    if([name isEqualToString:@"ms-settings:privacy-microphone"])
        name=@"x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone";
    else if(![name hasPrefix:@"https://"])return;
    [NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:name]];
}}
int et_mic_permission(void){@autoreleasepool{
    AVAuthorizationStatus state=[AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio];
    if(state!=AVAuthorizationStatusNotDetermined)return state==AVAuthorizationStatusAuthorized;
    // The Rust recording worker calls this, so AppKit can run the consent prompt.
    dispatch_semaphore_t done=dispatch_semaphore_create(0);
    __block BOOL granted=NO;
    [AVCaptureDevice requestAccessForMediaType:AVMediaTypeAudio completionHandler:^(BOOL ok){
        granted=ok; dispatch_semaphore_signal(done);
    }];
    if(dispatch_semaphore_wait(done,dispatch_time(DISPATCH_TIME_NOW,120LL*NSEC_PER_SEC)))return NO;
    return granted;
}}
void et_access(void){@autoreleasepool{
    NSDictionary *options=@{(__bridge NSString*)kAXTrustedCheckOptionPrompt:@YES};
    AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)options);
}}
int et_history_key(uint8_t *key,int create){@autoreleasepool{
    NSMutableDictionary *query=[@{
        (__bridge id)kSecClass:(__bridge id)kSecClassGenericPassword,
        (__bridge id)kSecAttrService:[bundle_id stringByAppendingString:@".history"],
        (__bridge id)kSecAttrAccount:@"local",
        (__bridge id)kSecReturnData:@YES
    }mutableCopy];
    CFTypeRef found=NULL;
    OSStatus status=SecItemCopyMatching((__bridge CFDictionaryRef)query,&found);
    if(status==errSecSuccess){
        NSData *bytes=CFBridgingRelease(found);
        if(bytes.length!=32)return 0;
        memcpy(key,bytes.bytes,32);
        return 1;
    }
    if(!create||status!=errSecItemNotFound||SecRandomCopyBytes(kSecRandomDefault,32,key)!=errSecSuccess)return 0;
    [query removeObjectForKey:(__bridge id)kSecReturnData];
    query[(__bridge id)kSecValueData]=[NSData dataWithBytes:key length:32];
    query[(__bridge id)kSecAttrAccessible]=(__bridge id)kSecAttrAccessibleWhenUnlockedThisDeviceOnly;
    return SecItemAdd((__bridge CFDictionaryRef)query,NULL)==errSecSuccess;
}}

static EventHotKeyRef chord,escape;
static EventHandlerRef hotkey_handler;
static int is_held;
static OSStatus hotkey_event(EventHandlerCallRef handler,EventRef e,void* context){
    EventHotKeyID id;
    if(GetEventParameter(e,kEventParamDirectObject,typeEventHotKeyID,NULL,sizeof(id),NULL,&id)!=noErr ||
       id.signature!=0x45535454)return eventNotHandledErr;
    BOOL down=GetEventKind(e)==kEventHotKeyPressed;
    if(id.id==ET_DICTATE){
        if(!chord)return noErr;
        if(down&&!is_held)emit_event(ET_HOTKEY,ET_DICTATE,0,0);
        is_held=down;
    }else if(down&&id.id==ET_CANCEL&&escape)emit_event(ET_HOTKEY,ET_CANCEL,0,0);
    return noErr;
}
int et_bind(int mods,int key){
    if(chord){UnregisterEventHotKey(chord);chord=NULL;}
    is_held=0;
    if(!key)return 1;
    unsigned int native=0;
    while(native<128&&codes[native]!=key)native++;
    if(native==128)return 0;
    UInt32 flags=((mods&1)?optionKey:0)|((mods&2)?controlKey:0)|((mods&4)?shiftKey:0)|((mods&8)?cmdKey:0);
    EventHotKeyID id={0x45535454,ET_DICTATE};
    return RegisterEventHotKey(native,flags,id,GetApplicationEventTarget(),0,&chord)==noErr;
}
void et_bind_escape(int enabled){
    if(escape){UnregisterEventHotKey(escape);escape=NULL;}
    if(enabled){
        EventHotKeyID id={0x45535454,ET_CANCEL};
        RegisterEventHotKey(kVK_Escape,0,id,GetApplicationEventTarget(),0,&escape);
    }
}
int et_mods(void){
    NSEventModifierFlags f=NSEvent.modifierFlags;
    return ((f&NSEventModifierFlagOption)?1:0)|((f&NSEventModifierFlagControl)?2:0)|
        ((f&NSEventModifierFlagShift)?4:0)|((f&NSEventModifierFlagCommand)?8:0);
}
int et_key(int key){return key==16?(et_mods()&4)!=0:0;}
int et_held(int mods,int key){return is_held&&((et_mods()&mods)==mods);}
uintptr_t et_identifier(void){return (uintptr_t)getpid();}
uintptr_t et_foreground(void){@autoreleasepool{
    NSRunningApplication *app=NSWorkspace.sharedWorkspace.frontmostApplication;
    return app?(uintptr_t)app.processIdentifier:0;
}}

// Remember a focused AX object by identity only. Do not query field contents.
static AXUIElementRef field;
static pid_t owner_pid;
static uint64_t generation=1;
static void discard_target(void){
    if(field)CFRelease(field);
    field=NULL;owner_pid=0;
}
static AXUIElementRef focused_element(pid_t pid){
    AXUIElementRef app=AXUIElementCreateApplication(pid);
    if(!app)return NULL;
    AXUIElementSetMessagingTimeout(app,.15);
    CFTypeRef value=NULL;
    AXError err=AXUIElementCopyAttributeValue(app,kAXFocusedUIElementAttribute,&value);
    CFRelease(app);
    if(err!=kAXErrorSuccess||!value)return NULL;
    if(CFGetTypeID(value)!=AXUIElementGetTypeID()){CFRelease(value);return NULL;}
    AXUIElementRef obj=(AXUIElementRef)value;
    AXUIElementSetMessagingTimeout(obj,.15);
    CFTypeRef subrole=NULL;
    AXUIElementCopyAttributeValue(obj,kAXSubroleAttribute,&subrole);
    if(subrole){
        BOOL secure=CFEqual(subrole,CFSTR("AXSecureTextField"));
        CFRelease(subrole);
        if(secure){CFRelease(obj);return NULL;}
    }
    return obj;
}
uint64_t et_destination(void){@autoreleasepool{
    pid_t pid=(pid_t)et_foreground();
    if(pid<=0||pid==getpid()||!AXIsProcessTrusted()){discard_target();return 0;}
    AXUIElementRef obj=focused_element(pid);
    if(!obj){discard_target();return 0;}
    if(field && pid==owner_pid && CFEqual(obj,field))CFRelease(obj);
    else{discard_target();field=obj;owner_pid=pid;generation++;}
    return generation;
}}
int et_type(uint64_t destination,const char *text){@autoreleasepool{
    if(!destination||et_mods()||et_destination()!=destination)return 0;
    NSString *s=string(text);
    if(s.length==0)return 0;
    Boolean writable=false;
    if(AXUIElementIsAttributeSettable(field,kAXSelectedTextAttribute,&writable)==kAXErrorSuccess&&writable){
        if(et_destination()!=destination||et_mods())return 0;
        AXError error=AXUIElementSetAttributeValue(field,kAXSelectedTextAttribute,(__bridge CFStringRef)s);
        if(error==kAXErrorSuccess)return 1;
        if(error==kAXErrorCannotComplete)return 0;
    }
    CGEventSourceRef source=CGEventSourceCreate(kCGEventSourceStatePrivate);
    if(!source)return 0;
    BOOL sent=YES;
    for(NSUInteger i=0;i<s.length;){
        if(et_destination()!=destination||et_mods()){sent=NO;break;}
        NSUInteger len=MIN((NSUInteger)16,s.length-i);
        if(i+len<s.length && CFStringIsSurrogateHighCharacter([s characterAtIndex:i+len-1]))len--;
        UniChar buffer[16];
        [s getCharacters:buffer range:NSMakeRange(i,len)];
        CGEventRef down=CGEventCreateKeyboardEvent(source,0,true);
        CGEventRef up=CGEventCreateKeyboardEvent(source,0,false);
        if(!down||!up){if(down)CFRelease(down);if(up)CFRelease(up);sent=NO;break;}
        CGEventSetFlags(down,0);CGEventSetFlags(up,0);
        CGEventKeyboardSetUnicodeString(down,len,buffer);
        CGEventKeyboardSetUnicodeString(up,len,buffer);
        CGEventPostToPid(owner_pid,down);CGEventPostToPid(owner_pid,up);
        CFRelease(down);CFRelease(up);i+=len;
    }
    CFRelease(source);
    return sent;
}}

static NSScreen* recording_monitor(pid_t pid,int position){
    NSPoint point=NSEvent.mouseLocation;
    NSArray<NSScreen*> *screens=NSScreen.screens;
    if(position!=3 && pid>0 && pid!=getpid() && AXIsProcessTrusted() && screens.count>1){
        AXUIElementRef app=AXUIElementCreateApplication(pid);
        if(app){
            AXUIElementSetMessagingTimeout(app,.1);
            CFTypeRef window=NULL;
            AXUIElementCopyAttributeValue(app,kAXFocusedWindowAttribute,&window);
            if(window){
                CFTypeRef at=NULL,size=NULL;
                AXUIElementCopyAttributeValue((AXUIElementRef)window,kAXPositionAttribute,&at);
                AXUIElementCopyAttributeValue((AXUIElementRef)window,kAXSizeAttribute,&size);
                CGPoint p;CGSize s;
                if(at&&size&&AXValueGetValue((AXValueRef)at,kAXValueTypeCGPoint,&p)&&AXValueGetValue((AXValueRef)size,kAXValueTypeCGSize,&s))
                    point=NSMakePoint(p.x+s.width/2.,NSMaxY(screens.firstObject.frame)-p.y-s.height/2.);
                if(at)CFRelease(at);
                if(size)CFRelease(size);
                CFRelease(window);
            }
            CFRelease(app);
        }
    }
    for(NSScreen* s in screens)if(NSPointInRect(point,s.frame))return s;
    return NSScreen.mainScreen;
}
double et_hud_scale(uintptr_t target,int pos){@autoreleasepool{
    if(!recording_screen || pos==3 || ![NSScreen.screens containsObject:recording_screen])
        recording_screen=recording_monitor((pid_t)target,pos);
    return recording_screen.backingScaleFactor;
}}
void et_hud(const uint8_t* pixels,int w,int h,uintptr_t target,int pos,int alpha){@autoreleasepool{
    if(!recording_screen)recording_screen=recording_monitor((pid_t)target,pos);
    NSRect area=recording_screen.visibleFrame;
    CGFloat x=NSMidX(area)-130,y=NSMinY(area);
    if(pos==1)y=NSMaxY(area)-100;
    else if(pos==2)x=NSMaxX(area)-276;
    else if(pos==3){x=NSEvent.mouseLocation.x-130;y=NSEvent.mouseLocation.y-116;}
    x=MAX(NSMinX(area),MIN(x,NSMaxX(area)-260));
    y=MAX(NSMinY(area),MIN(y,NSMaxY(area)-100));
    [panel setFrameOrigin:NSMakePoint(floor(x),floor(y))];
    update(hud,pixels,w,h);
    panel.alphaValue=alpha/255.;
    if(!panel.isVisible)[panel orderFrontRegardless];
}}
void et_hud_hide(void){@autoreleasepool{[panel orderOut:nil];recording_screen=nil;}}
double et_scale(void){return ui_scale*MAX(1.,settings.backingScaleFactor);}
void et_show(int show){@autoreleasepool{
    if(show){
        status_item.button.title=@"";
        [NSApp activateIgnoringOtherApps:YES];
        [settings makeKeyAndOrderFront:nil];
        [settings makeFirstResponder:canvas];
    }else[settings orderOut:nil];
}}
int et_can_hide(void){return status_item!=nil && status_item.isVisible;}
int et_visible(void){return settings.isVisible && !settings.isMiniaturized;}
void et_timer(int ms){@autoreleasepool{
    interval_ms=ms;
    deadline=ms?[NSDate dateWithTimeIntervalSinceNow:ms/1000.]:nil;
}}
void et_dispatch(void){@autoreleasepool{
    // Bounded wait also services callbacks from Carbon's hotkey event source.
    NSDate *until=[NSDate dateWithTimeIntervalSinceNow:.15];
    if(deadline && [deadline compare:until]==NSOrderedAscending)until=deadline;
    NSEvent *event=[NSApp nextEventMatchingMask:NSEventMaskAny untilDate:until
        inMode:NSDefaultRunLoopMode dequeue:YES];
    if(event)[NSApp sendEvent:event];
    if(deadline && deadline.timeIntervalSinceNow<=0){
        emit_event(ET_TICK,0,0,0);
        deadline=[NSDate dateWithTimeIntervalSinceNow:interval_ms/1000.];
    }
    [NSApp updateWindows];
}}

static NSMenuItem* item(NSString* title,SEL selector,NSString* shortcut,id obj){
    NSMenuItem *i=[[NSMenuItem alloc]initWithTitle:title action:selector keyEquivalent:shortcut];
    i.target=obj;
    return i;
}
int et_init(ETEmit emit,int toggle,const char* data,const unsigned char* icon,size_t length){@autoreleasepool{
    emit_event=emit;
    NSString *notification=[bundle_id stringByAppendingString:@".reopen"];
    if(!getenv("EASYSTT_UI_TEST")){
        for(NSRunningApplication *other in [NSRunningApplication runningApplicationsWithBundleIdentifier:bundle_id]){
            if(other.processIdentifier!=getpid() && !other.isTerminated){
                [NSDistributedNotificationCenter.defaultCenter postNotificationName:notification
                    object:toggle?@"toggle":@"show" userInfo:nil deliverImmediately:YES];
                return 0;
            }
        }
    }
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
    delegate=[ETDelegate new];NSApp.delegate=delegate;
    [NSDistributedNotificationCenter.defaultCenter addObserver:delegate selector:@selector(otherInstance:)
        name:notification object:nil];
    [NSDistributedNotificationCenter.defaultCenter addObserver:delegate selector:@selector(themeChanged:)
        name:@"AppleInterfaceThemeChangedNotification" object:nil];
    NSMenu *bar=[NSMenu new];
    NSMenuItem *appMenu=[NSMenuItem new], *editMenu=[NSMenuItem new];
    [bar addItem:appMenu];[bar addItem:editMenu];
    appMenu.submenu=[[NSMenu alloc]initWithTitle:@"EasySTT"];
    [appMenu.submenu addItem:item(@"EasySTT",@selector(openSettings:),@",",delegate)];
    [appMenu.submenu addItem:item(@"Close",@selector(performClose:),@"w",nil)];
    [appMenu.submenu addItem:item(@"Quit EasySTT",@selector(quit:),@"q",delegate)];
    editMenu.submenu=[[NSMenu alloc]initWithTitle:@"Edit"];
    [editMenu.submenu addItem:item(@"Copy",@selector(copy:),@"c",nil)];
    [editMenu.submenu addItem:item(@"Select All",@selector(selectAll:),@"a",nil)];
    NSApp.mainMenu=bar;
    [NSApp finishLaunching];
    NSRect work=NSScreen.mainScreen.visibleFrame;
    ui_scale=MAX(.5,MIN(1.,MIN((work.size.width-20)/920.,(work.size.height-48)/622.)));
    NSRect size=NSMakeRect(0,0,round(920*ui_scale),round(622*ui_scale));
    settings=[[ETWindow alloc]initWithContentRect:size
        styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskMiniaturizable
        backing:NSBackingStoreBuffered defer:NO];
    settings.title=@"EasySTT";settings.delegate=delegate;
    settings.releasedWhenClosed=NO;settings.acceptsMouseMovedEvents=YES;
    canvas=[[ETCanvas alloc]initWithFrame:size];
    settings.contentView=canvas;
    [settings center];
    NSRect box=NSMakeRect(0,0,260,100);
    panel=[[NSPanel alloc]initWithContentRect:box styleMask:NSWindowStyleMaskBorderless|NSWindowStyleMaskNonactivatingPanel
        backing:NSBackingStoreBuffered defer:NO];
    panel.opaque=NO;panel.backgroundColor=NSColor.clearColor;panel.ignoresMouseEvents=YES;
    panel.hasShadow=NO;panel.hidesOnDeactivate=NO;panel.releasedWhenClosed=NO;
    panel.level=NSStatusWindowLevel;
    panel.collectionBehavior=NSWindowCollectionBehaviorCanJoinAllSpaces|NSWindowCollectionBehaviorFullScreenAuxiliary|
        NSWindowCollectionBehaviorIgnoresCycle;
    hud=[[ETCanvas alloc]initWithFrame:box];panel.contentView=hud;
    status_item=[NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
    NSImage* logo=[[NSImage alloc]initWithData:[NSData dataWithBytes:icon length:length]];
    logo.size=NSMakeSize(19,19);
    status_item.button.image=logo;
    status_item.button.imagePosition=NSImageLeft;
    status_item.button.target=delegate;status_item.button.action=@selector(statusClicked:);
    [status_item.button sendActionOn:NSEventMaskLeftMouseUp|NSEventMaskRightMouseUp];
    EventTypeSpec events[]={{kEventClassKeyboard,kEventHotKeyPressed},{kEventClassKeyboard,kEventHotKeyReleased}};
    if(InstallEventHandler(GetApplicationEventTarget(),hotkey_event,2,events,NULL,&hotkey_handler)!=noErr)return -1;
    if(toggle)emit_event(ET_TOGGLE,0,0,0);
    return 1;
}}
void et_cleanup(void){@autoreleasepool{
    et_bind(0,0);et_bind_escape(0);
    if(hotkey_handler)RemoveEventHandler(hotkey_handler);
    discard_target();
    [NSDistributedNotificationCenter.defaultCenter removeObserver:delegate];
    if(status_item)[NSStatusBar.systemStatusBar removeStatusItem:status_item];
    [panel orderOut:nil];[settings orderOut:nil];
    settings.delegate=nil;NSApp.delegate=nil;status_menu=nil;status_item=nil;
    settings=nil;panel=nil;canvas=nil;hud=nil;delegate=nil;
}}
