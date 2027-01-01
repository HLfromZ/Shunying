#import <AppKit/AppKit.h>
#include "local_time.h"
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <Vision/Vision.h>
#import <pthread.h>
#import <objc/runtime.h>
#import <CoreImage/CoreImage.h>

typedef struct { uint32_t id; int32_t left,top; uint32_t w,h; float scale,range; } Screen;

static NSWindow *find(const char *name) {
    NSString *s=[NSString stringWithUTF8String:name];
    for (NSWindow *w in NSApp.windows) if ([w.title isEqualToString:s]) return w;
    return nil;
}

int sy_screens(Screen *out,int limit) {
    NSArray<NSScreen*> *list=NSScreen.screens;
    int n=0;
    for(NSScreen *s in list) {
        if(n>=limit) break;
        CGDirectDisplayID did=[s.deviceDescription[@"NSScreenNumber"] unsignedIntValue];
        double scale=s.backingScaleFactor;
        NSRect frame=s.frame;
        Screen v={did, round(frame.origin.x), round(NSMaxY(list.firstObject.frame)-NSMaxY(frame)),
                  round(frame.size.width*scale),round(frame.size.height*scale),scale,s.maximumPotentialExtendedDynamicRangeColorComponentValue};
        if(n && NSPointInRect(NSEvent.mouseLocation,frame)) {out[n]=out[0];out[0]=v;}
        else out[n]=v;
        n++;
    }
    return n;
}
// CPUI normally repaints on widget transitions. A whole display is one
// widget, so forward movement within it to the view's coalesced redraw.
@interface SYCanvasTracking : NSObject
@property(nonatomic,strong) id monitor;
@end
@implementation SYCanvasTracking
- (void)dealloc {
    if (_monitor) [NSEvent removeMonitor:_monitor];
}
@end
static void trackCanvas(NSWindow *window) {
    static char trackingKey;
    if (objc_getAssociatedObject(window, &trackingKey)) return;
    window.acceptsMouseMovedEvents=YES;
    __weak NSWindow *owner=window;
    SYCanvasTracking *tracking=[SYCanvasTracking new];
    tracking.monitor=[NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskMouseMoved|NSEventMaskMouseEntered
        handler:^NSEvent *(NSEvent *event) {
            NSWindow *w=owner;
            if (w && event.window==w) [w.contentView setNeedsDisplay:YES];
            return event;
        }];
    objc_setAssociatedObject(window,&trackingKey,tracking,OBJC_ASSOCIATION_RETAIN_NONATOMIC);
}

bool sy_picker_point(Screen s,float *xy) {
    NSPoint at=NSEvent.mouseLocation;
    xy[0]=at.x-s.left;
    xy[1]=NSMaxY(NSScreen.screens.firstObject.frame)-at.y-s.top;
    return xy[0]>=0 && xy[1]>=0 && xy[0]<s.w/s.scale && xy[1]<s.h/s.scale;
}
void sy_pin_frame(const char *title,Screen s,uint32_t x,uint32_t y,uint32_t width,uint32_t height){
    NSWindow *window=find(title);
    if(!window)return;
    window.hasShadow=NO;
    window.animationBehavior=NSWindowAnimationBehaviorNone;
    double scale=s.scale;
    [window setFrame:NSMakeRect(s.left+x/scale,NSMaxY(NSScreen.screens.firstObject.frame)-s.top-(y+height)/scale,
        width/scale,height/scale) display:NO];
}
void sy_place(const char *name,Screen s,bool focus) {
    NSWindow *w=find(name);
    if (!w) return;
    trackCanvas(w);
    double dx=s.w/s.scale,dy=s.h/s.scale;
    w.animationBehavior=NSWindowAnimationBehaviorNone;
    w.hasShadow=NO;
    w.level=NSPopUpMenuWindowLevel+1;
    w.collectionBehavior=NSWindowCollectionBehaviorCanJoinAllSpaces|NSWindowCollectionBehaviorFullScreenAuxiliary;
    NSRect pos=NSMakeRect(s.left,NSMaxY(NSScreen.screens.firstObject.frame)-s.top-dy,dx,dy);
    if(!NSEqualRects(pos,w.frame)) [w setFrame:pos display:NO];
    if(focus){[NSApp activateIgnoringOtherApps:YES]; [w makeKeyWindow];}
}

bool sy_authorized(void){return CGPreflightScreenCaptureAccess();}
bool sy_request(void){
    if (sy_authorized())return true;
    return CGRequestScreenCaptureAccess();
}

// Only display descriptors are retained. No pixel is sampled at startup.
static NSDictionary<NSNumber*, SCContentFilter*> *availableDisplays;
static NSDictionary<NSNumber*, SCContentFilter*> *withoutSelf;
static SCContentFilter *earlyFilter;
static CGDirectDisplayID earlyDisplay;
bool sy_early(uint32_t ident){
    @synchronized (SCDisplay.class){
        earlyFilter=ident?withoutSelf[@(ident)]:nil;
        earlyDisplay=ident;
        if(getenv("SHUNYING_TRACE"))NSLog(@"picker display=%u excluded=%d",ident,earlyFilter!=nil);
        return earlyFilter!=nil;
    }
}
static SCContentFilter *lookup(uint32_t ident) {
    @synchronized (SCDisplay.class) {
        if(ident==earlyDisplay && earlyFilter)return earlyFilter;
        return availableDisplays[@(ident)];
    }
}
static void refresh(dispatch_block_t done) {
    [SCShareableContent getShareableContentExcludingDesktopWindows:YES onScreenWindowsOnly:NO
        completionHandler:^(SCShareableContent *c, NSError *error) {
            NSMutableDictionary *fresh=[NSMutableDictionary dictionary];
            NSMutableDictionary *clean=[NSMutableDictionary dictionary];
            SCRunningApplication *own=nil;
            for(SCRunningApplication *app in c.applications)
                if(app.processID==getpid()){own=app;break;}
            if(!own)for(SCWindow *w in c.windows){
                if(w.owningApplication.processID==getpid()){own=w.owningApplication;break;}
            }
            if(getenv("SHUNYING_TRACE"))NSLog(@"picker source=%d",own!=nil);
            if(!error)for(SCDisplay *s in c.displays) {
                // Future windows belonging to this process are excluded too.
                if(own)clean[@(s.displayID)]=[[SCContentFilter alloc]initWithDisplay:s excludingApplications:@[own] exceptingWindows:@[]];
                fresh[@(s.displayID)]=[[SCContentFilter alloc] initWithDisplay:s excludingWindows:@[]];
            }
            @synchronized (SCDisplay.class) { availableDisplays=fresh.copy;withoutSelf=clean.copy; }
            done();
        }];
}
static void topology(void) {
    // EDR headroom also generates screen-parameter notifications. Rebuilding
    // every filter while brightness is ramping can block a capture for seconds.
    static NSArray *previous;
    NSMutableArray *key=[NSMutableArray array];
    for (NSScreen *s in NSScreen.screens) {
        [key addObject:@[s.deviceDescription[@"NSScreenNumber"],
                         [NSValue valueWithRect:s.frame], @(s.backingScaleFactor)]];
    }
    if ([previous isEqualToArray:key])return;
    previous=key.copy;
    // A tray process can have no shareable window at startup. Supply a
    // non-activating, fully transparent view only for process discovery.
    NSPanel *probe=[[NSPanel alloc]initWithContentRect:NSMakeRect(0,0,16,16)
        styleMask:NSWindowStyleMaskBorderless|NSWindowStyleMaskNonactivatingPanel
        backing:NSBackingStoreBuffered defer:NO];
    probe.opaque=NO;probe.backgroundColor=NSColor.clearColor;probe.hasShadow=NO;
    probe.ignoresMouseEvents=YES;probe.animationBehavior=NSWindowAnimationBehaviorNone;
    [probe orderBack:nil];
    refresh(^{dispatch_async(dispatch_get_main_queue(),^{[probe orderOut:nil];});});
}
void sy_warm(void) {
    // winit uses the NSWindow address as its ID. A queued Destroyed event
    // must not close a pin or receipt allocated at the same address.
    [NSNotificationCenter.defaultCenter addObserverForName:NSWindowWillCloseNotification
        object:nil queue:nil usingBlock:^(NSNotification *note) {
            NSWindow *window=note.object;
            if (![window.title hasPrefix:@"Shunying | "]) return;
            // The close observer can run before winit's delegate. Enqueue the
            // release after both callbacks, in winit's default run-loop mode.
            CFTypeRef closing=CFBridgingRetain(window);
            CFRunLoopRef loop=CFRunLoopGetMain();
            CFRunLoopPerformBlock(loop,kCFRunLoopDefaultMode,^{
                CFRunLoopPerformBlock(loop,kCFRunLoopDefaultMode,^{ CFRelease(closing); });
            });
        }];
    if (!sy_authorized()) return;
    topology();
    [NSNotificationCenter.defaultCenter addObserverForName:NSApplicationDidChangeScreenParametersNotification
        object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *note) {
            (void)note;
            topology();
        }];
}
typedef struct { void *owner; const uint8_t *base; size_t pitch; } ReadView;
// CLI snapshots do not have CPUI's AppKit loop pumping completion events.
static bool timed_out(dispatch_semaphore_t gate,int seconds){
    dispatch_time_t deadline=dispatch_time(DISPATCH_TIME_NOW,seconds*NSEC_PER_SEC);
    if(!NSThread.isMainThread) return dispatch_semaphore_wait(gate,deadline)!=0;
    NSTimeInterval stop=NSProcessInfo.processInfo.systemUptime+seconds;
    while(dispatch_semaphore_wait(gate,DISPATCH_TIME_NOW)){
        if(NSProcessInfo.processInfo.systemUptime>=stop)return true;
        CFRunLoopRunInMode(kCFRunLoopDefaultMode,0.003,true);
    }
    return false;
}
// Restrict exclusions to the two helper windows for the current scroll.
static CGWindowID frameID,barID;
static SCContentFilter *panFilter;
static SCContentFilter *scrollFilter(uint32_t ident,SCContentFilter *normal){
    CGWindowID f,b;
    @synchronized (SCDisplay.class){
        f=frameID;b=barID;
        if(!f && !b)return normal;
        if(panFilter)return panFilter;
    }
    dispatch_semaphore_t gate=dispatch_semaphore_create(0);
    __block SCContentFilter *result=nil;
    [SCShareableContent getShareableContentExcludingDesktopWindows:YES onScreenWindowsOnly:NO
        completionHandler:^(SCShareableContent *c,NSError *err){
            if(err){dispatch_semaphore_signal(gate);return;}
            NSMutableArray *excluded=[NSMutableArray array];
            for(SCWindow *w in c.windows)
                if(w.windowID==f||w.windowID==b)[excluded addObject:w];
            for(SCDisplay *s in c.displays)
                if(s.displayID==ident)result=[[SCContentFilter alloc]initWithDisplay:s excludingWindows:excluded];
            dispatch_semaphore_signal(gate);
        }];
    if(timed_out(gate,2))return nil;
    @synchronized (SCDisplay.class){
        if(frameID==f && barID==b)panFilter=result;
    }
    return result;
}
int sy_snapshot(Screen screen, bool cursor, ReadView *view){
 @autoreleasepool {
    pthread_set_qos_class_self_np(QOS_CLASS_USER_INITIATED,0);
    double start=NSProcessInfo.processInfo.systemUptime;
    // The cached filter exists only after ScreenCaptureKit granted access.
    // ScreenCaptureKit still authorizes every frame and reports revocation.
    if(!lookup(screen.id)&&!sy_authorized())return 1;
    double permitted=NSProcessInfo.processInfo.systemUptime;
    dispatch_semaphore_t gate=dispatch_semaphore_create(0);
    SCContentFilter *d=lookup(screen.id);
    if(!d){
        refresh(^{dispatch_semaphore_signal(gate);});
        if(timed_out(gate,4))return 6;
        d=lookup(screen.id);
        if(!d)return 3;
    }
    double located=NSProcessInfo.processInfo.systemUptime;
    __block id retained=nil;
    SCContentFilter *filter=scrollFilter(screen.id,d);
    if(!filter)return 6;
    SCStreamConfiguration *cfg=[SCStreamConfiguration streamConfigurationWithPreset:SCStreamConfigurationPresetCaptureHDRStreamLocalDisplay];
    cfg.width=screen.w;cfg.height=screen.h;cfg.showsCursor=cursor;cfg.minimumFrameInterval=kCMTimeZero;
    cfg.pixelFormat=kCVPixelFormatType_64RGBAHalf;
    cfg.colorSpaceName=kCGColorSpaceExtendedLinearITUR_2020;
    double configured=NSProcessInfo.processInfo.systemUptime;
    [SCScreenshotManager captureImageWithFilter:filter configuration:cfg completionHandler:^(CGImageRef image,NSError *err){
        if (!err && image) retained=(__bridge id)image;
        dispatch_semaphore_signal(gate);
    }];
    double requested=NSProcessInfo.processInfo.systemUptime;
    if(timed_out(gate,5))return 2;
    double done=NSProcessInfo.processInfo.systemUptime;
    if(getenv("SHUNYING_TRACE"))NSLog(@"ms permission=%.1f filter=%.1f config=%.1f request=%.1f frame=%.1f",(permitted-start)*1000,(located-permitted)*1000,(configured-located)*1000,(requested-configured)*1000,(done-requested)*1000);
    CGImageRef buf=(__bridge CGImageRef)retained;
    if(!buf || CGImageGetWidth(buf)!=screen.w || CGImageGetHeight(buf)!=screen.h) return 3;
    if(getenv("SHUNYING_TRACE"))NSLog(@"snapshot: %@ %zu %u headroom %.3f",CGColorSpaceGetName(CGImageGetColorSpace(buf)),CGImageGetBitsPerPixel(buf),CGImageGetBitmapInfo(buf),CGImageGetContentHeadroom(buf));
    if(CGImageGetBitsPerPixel(buf)!=64||!(CGImageGetBitmapInfo(buf)&kCGBitmapFloatComponents))return 4;
    CFDataRef data=CGDataProviderCopyData(CGImageGetDataProvider(buf));
    if(!data)return 5;
    view->pitch=CGImageGetBytesPerRow(buf);
    view->base=CFDataGetBytePtr(data);
    view->owner=(void *)data;
    return view->base&&(size_t)CFDataGetLength(data)>=view->pitch*screen.h?0:5;
 }
}
void sy_unlock(void *owner){if(owner)CFRelease(owner);}
typedef uint8_t *(*Allocate)(void *,size_t);
static bool writePasteboard(NSPasteboard *pb,const char *path,const uint8_t *bytes,size_t len){
 @autoreleasepool {
    NSPasteboardItem *item=[NSPasteboardItem new];
    if(path){
        NSString *p=[NSString stringWithUTF8String:path];
        if(!p || ![item setString:[NSURL fileURLWithPath:p].absoluteString forType:NSPasteboardTypeFileURL])return NO;
    }
    if(!path || len){
        NSData *data=[NSData dataWithBytes:bytes length:len];
        if(![item setData:data forType:path?NSPasteboardTypePNG:NSPasteboardTypeString])return NO;
    }
    [pb clearContents];
    return [pb writeObjects:@[item]];
 }
}
static size_t readPasteboard(NSPasteboard *pb,void *context,Allocate allocate,bool *file){
 @autoreleasepool{
   NSData *data=[pb dataForType:NSPasteboardTypePNG]?:[pb dataForType:@"public.jpeg"];
   if(!data){
      NSString *value=[pb stringForType:NSPasteboardTypeFileURL];
      NSURL *url=value?[NSURL URLWithString:value]:nil;
      if(url.isFileURL && !url.host.length && url.path.isAbsolutePath){
          data=[url.path dataUsingEncoding:NSUTF8StringEncoding];
          *file=true;
      }
   }
   if(!data){
      NSData *t=[pb dataForType:NSPasteboardTypeTIFF];
      if(t)data=[[NSBitmapImageRep imageRepWithData:t] representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
   }
   if(!data.length)return 0;
   uint8_t *dst=allocate(context,data.length);
   if(!dst)return 0;
   [data getBytes:dst length:data.length];
   return data.length;
 }
}
bool sy_copy(const char *path,const uint8_t* bytes,size_t len){
 return writePasteboard(NSPasteboard.generalPasteboard,path,bytes,len);
}
size_t sy_paste(void *context,Allocate allocate,bool *file){
 return readPasteboard(NSPasteboard.generalPasteboard,context,allocate,file);
}
size_t sy_test_board(const char *path,const uint8_t *data,size_t n,void *context,Allocate allocate,bool *file){
 @autoreleasepool{
   NSPasteboard *board=[NSPasteboard pasteboardWithUniqueName];
   bool ok=writePasteboard(board,path,data,n);
   NSPasteboardItem *item=board.pasteboardItems.firstObject;
   NSURL *url=[NSURL URLWithString:[item stringForType:NSPasteboardTypeFileURL]];
   ok=ok && [url.path isEqualToString:[NSString stringWithUTF8String:path]] && item.types.count==(n?2:1);
   size_t count=ok?readPasteboard(board,context,allocate,file):0;
   [board releaseGlobally];
   return count;
 }
}
bool sy_ocr(const uint8_t* rgba,uint32_t w,uint32_t h,char *dst,size_t cap){
 @autoreleasepool{
    NSData *pixels=[NSData dataWithBytesNoCopy:(void*)rgba length:w*h*4 freeWhenDone:NO];
    CGColorSpaceRef space=CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CIImage *im=[CIImage imageWithBitmapData:pixels bytesPerRow:w*4 size:CGSizeMake(w,h) format:kCIFormatRGBA8 colorSpace:space];
    CGColorSpaceRelease(space);
    VNRecognizeTextRequest *request=[VNRecognizeTextRequest new];
    request.recognitionLevel=VNRequestTextRecognitionLevelAccurate;
    request.recognitionLanguages=@[@"zh-Hans",@"en-US"];
    VNImageRequestHandler *job=[[VNImageRequestHandler alloc]initWithCIImage:im options:@{}];
    if(![job performRequests:@[request] error:nil])return false;
    NSMutableArray *lines=[NSMutableArray array];
    for(VNRecognizedTextObservation *item in request.results){
        NSString *s=[item topCandidates:1].firstObject.string;if(s){
          CGRect r=item.boundingBox;
          [lines addObject:[NSString stringWithFormat:@"%.1f,%.1f,%.1f,%.1f\t%@",r.origin.x*w,(1-CGRectGetMaxY(r))*h,r.size.width*w,r.size.height*h,s]];
        }
    }
    return [[lines componentsJoinedByString:@"\n"]getCString:dst maxLength:cap encoding:NSUTF8StringEncoding];
 }
}

#import <ApplicationServices/ApplicationServices.h>
typedef struct {int32_t x,y,w,h;uint64_t handle;uint32_t pid;} Target;
// Notification Center can leave a completely transparent, display-sized
// host above normal windows, even though CGWindowAlpha reports 1. Preserve
// the smaller, visible panels as valid targets.
static bool notificationHost(pid_t pid, int level, CGRect bounds) {
    if (level <= NSNormalWindowLevel) return false;
    CGDirectDisplayID display;
    uint32_t count = 0;
    if (CGGetDisplaysWithPoint(CGPointMake(CGRectGetMidX(bounds), CGRectGetMidY(bounds)), 1, &display, &count) != kCGErrorSuccess ||
        !count || !CGRectContainsRect(bounds, CGDisplayBounds(display))) return false;
    NSRunningApplication *owner = [NSRunningApplication runningApplicationWithProcessIdentifier:pid];
    return [owner.bundleIdentifier isEqualToString:@"com.apple.notificationcenterui"];
}
int sy_list(Target *out,int limit,bool includeApp) {
 @autoreleasepool {
    NSArray *items=CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly|kCGWindowListExcludeDesktopElements,0));
    int n=0;
    for(NSDictionary *info in items){
      pid_t pid=[info[(__bridge NSString*)kCGWindowOwnerPID] intValue];
      int z=[info[(__bridge NSString*)kCGWindowLayer] intValue];
      if((!includeApp && pid==getpid()) || z<0 || z>101 || [info[(__bridge NSString*)kCGWindowAlpha]doubleValue]<=0)continue;
      CGRect r;
      if(!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)info[(__bridge NSString*)kCGWindowBounds],&r)||r.size.width<10||r.size.height<10)continue;
      if(notificationHost(pid,z,r))continue;
      uint32_t wid=[info[(__bridge NSString*)kCGWindowNumber] unsignedIntValue];
      out[n++]=(Target){r.origin.x,r.origin.y,r.size.width,r.size.height,wid,(uint32_t)pid};
      if(n==limit)break;
    }
    return n;
 }
}
int sy_elements(Target win,int x,int y,Target *out,int limit){
 if(!AXIsProcessTrusted())return 0;
 AXUIElementRef app=AXUIElementCreateApplication(win.pid);
 AXUIElementSetMessagingTimeout(app,0.07);
 AXUIElementRef node=NULL;
 AXUIElementCopyElementAtPosition(app,x,y,&node);
 int n=0;
 for(int depth=0;node&&depth<16&&n<limit;depth++){
   CFTypeRef p=NULL,s=NULL,parent=NULL;
   AXUIElementCopyAttributeValue(node,kAXPositionAttribute,&p);
   AXUIElementCopyAttributeValue(node,kAXSizeAttribute,&s);
   CGPoint pt; CGSize size;
   if(p&&s&&CFGetTypeID(p)==AXValueGetTypeID()&&CFGetTypeID(s)==AXValueGetTypeID()&&
       AXValueGetValue(p,kAXValueCGPointType,&pt)&&AXValueGetValue(s,kAXValueCGSizeType,&size))
       out[n++]=(Target){pt.x,pt.y,size.width,size.height,win.handle,win.pid};
   if(p)CFRelease(p);if(s)CFRelease(s);
   AXUIElementCopyAttributeValue(node,kAXParentAttribute,&parent);CFRelease(node);
   node=(AXUIElementRef)parent;
 }
 if(node)CFRelease(node);CFRelease(app);return n;
}
int sy_modifiers(void){
 NSEventModifierFlags f=NSEvent.modifierFlags;
 return ((f&NSEventModifierFlagCommand)?1:0)|((f&NSEventModifierFlagShift)?2:0);
}
bool sy_scroll(int x,int y,int dx,int dy){
 if(!CGPreflightPostEventAccess())return false;
 CGEventRef wheel=CGEventCreateScrollWheelEvent(NULL,kCGScrollEventUnitPixel,2,-dy,-dx);
 if(!wheel)return false;
 CGEventSetLocation(wheel,CGPointMake(x,y));
 CGEventPost(kCGSessionEventTap,wheel);CFRelease(wheel);return true;
}
bool sy_overlay(const char *title,int mode,int x,int y,int width,int height,bool active){
 NSWindow *w=find(title);
 if(mode==3||mode==4||!mode){
   @synchronized (SCDisplay.class){
     if(mode==3)barID=(CGWindowID)w.windowNumber;
     if(mode==4)frameID=(CGWindowID)w.windowNumber;
     if(!mode && !strcmp(title,"Shunying | Scroll Frame"))frameID=0;
     if(!mode && !strcmp(title,"Shunying | Panorama"))barID=0;
     if(mode||(!frameID&&!barID))panFilter=nil;
   }
 }
 if(!w)return false;
 if(mode==2)trackCanvas(w);
 if(!mode){[w orderOut:nil];return true;}
 w.animationBehavior=NSWindowAnimationBehaviorNone;
 w.hasShadow=NO;
 w.backgroundColor=NSColor.clearColor;w.opaque=NO;
 w.level=NSPopUpMenuWindowLevel+(mode==4?2:mode);
 if(mode==4)w.ignoresMouseEvents=YES;
 w.sharingType=NSWindowSharingNone;
 w.collectionBehavior=NSWindowCollectionBehaviorCanJoinAllSpaces|NSWindowCollectionBehaviorFullScreenAuxiliary;
 [w setFrame:NSMakeRect(x,NSMaxY(NSScreen.screens.firstObject.frame)-y-height,width,height) display:NO];
 if(mode==1){
   w.ignoresMouseEvents=!active;
   if(active){[NSApp activateIgnoringOtherApps:YES];[w makeKeyAndOrderFront:nil];}
 }
 return true;
}
void sy_unfocus(void){[NSApp deactivate];}
void sy_opacity(const char *title,float alpha){NSWindow *w=find(title);w.alphaValue=alpha;}
bool sy_choose(char *p,size_t cap){
 NSOpenPanel *panel=[NSOpenPanel openPanel];panel.canChooseFiles=NO;panel.canChooseDirectories=YES;
 panel.allowsMultipleSelection=NO;panel.canCreateDirectories=YES;
 return [panel runModal]==NSModalResponseOK && [panel.URL.path getCString:p maxLength:cap encoding:NSUTF8StringEncoding];
}


int sy_login(int enable){
 @autoreleasepool{
#ifdef SHUNYING_INSTALLED
 NSString *label=@"dev.shunying.app";
#else
 NSString *label=@"dev.shunying.lab.preview02";
#endif
 NSString *folder=[NSHomeDirectory() stringByAppendingPathComponent:@"Library/LaunchAgents"];
 NSString *path=[folder stringByAppendingPathComponent:[label stringByAppendingString:@".plist"]];
 NSFileManager *fs=NSFileManager.defaultManager;
 BOOL exists=[fs fileExistsAtPath:path];
 if(enable<0)return exists;
 if(!enable)return !exists||[fs removeItemAtPath:path error:nil]?0:-1;
 if(![fs createDirectoryAtPath:folder withIntermediateDirectories:YES attributes:nil error:nil])return -1;
 NSString *bin=NSBundle.mainBundle.executablePath;
 if(!bin || [bin containsString:@"/AppTranslocation/"])return -1;
 NSDictionary *entry=@{@"Label":label,@"ProgramArguments":@[bin,@"--background"],@"RunAtLoad":@YES,@"ProcessType":@"Interactive"};
 return [entry writeToFile:path atomically:YES]?1:-1;
 }
}
void sy_language(uint8_t *dst,int n){
 [NSLocale.preferredLanguages.firstObject getCString:(char *)dst maxLength:n encoding:NSUTF8StringEncoding];
}

bool sy_open_path(const char *path, bool reveal) {
    @autoreleasepool {
        NSString *name=[NSString stringWithUTF8String:path];
        if(!name || !name.isAbsolutePath)return false;
        NSURL *url=[NSURL fileURLWithPath:name];
        if(!reveal)return [NSWorkspace.sharedWorkspace openURL:url];
        [NSWorkspace.sharedWorkspace activateFileViewerSelectingURLs:@[url]];
        return true;
    }
}
