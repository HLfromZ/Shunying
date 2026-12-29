// SPDX-License-Identifier: Apache-2.0
// Modified for Shunying since the 0.3.9 reference. See docs/lineage.json and NOTICE.txt.
// Only intercept scroll events received by the live drawing windows.
// Retain original scroll data so trackpad phases, momentum, modifiers and
// both axes survive delivery to the application under the pointer.
#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>

typedef bool (*InkWheel)(const void *, float, float, float);
typedef bool (*InkErase)(const void *, float, float, bool);

@interface ShunyingInkInput : NSObject {
    CGEventTimestamp _forwarded[16];
    unsigned _next;
}
@property(nonatomic) const void *context;
@property(nonatomic) InkWheel wheel;
@property(nonatomic) InkErase erase;
@property(nonatomic,weak) NSWindow *canvas;
@property(nonatomic,weak) NSWindow *toolbar;
@property(nonatomic,strong) id monitor;
@property(nonatomic) CFMachPortRef tap;
@property(nonatomic) BOOL consumed;
@property(nonatomic) BOOL attempted;
@property(nonatomic) BOOL restoring;
@property(nonatomic) BOOL drawing;
@end

static CGEventRef rightClick(CGEventTapProxy proxy, CGEventType type, CGEventRef event, void *context) {
    (void)proxy;
    ShunyingInkInput *input = (__bridge ShunyingInkInput *)context;
    if (type == kCGEventTapDisabledByTimeout || type == kCGEventTapDisabledByUserInput) {
        if (input.tap) CGEventTapEnable(input.tap, true);
        return event;
    }
    if (type == kCGEventRightMouseDown) {
        NSWindow *canvas = input.canvas;
        NSPoint point = NSEvent.mouseLocation;
        NSRect r = canvas.frame;
        input.consumed = canvas.visible && NSPointInRect(point,r)
            && !(input.toolbar.visible && NSPointInRect(point,input.toolbar.frame))
            && input.erase(input.context, (point.x-NSMinX(r))/NSWidth(r),
                           (NSMaxY(r)-point.y)/NSHeight(r), true);
    }
    if (!input.consumed) return event;
    if (type == kCGEventRightMouseUp) {
        input.consumed = NO;
        input.erase(input.context,0,0,false);
    }
    return NULL;
}

@implementation ShunyingInkInput
- (void)stopErasing {
    if (self.tap) {
        CFMachPortInvalidate(self.tap);
        CFRelease(self.tap);
        self.tap = NULL;
    }
    self.consumed = NO;
    self.attempted = NO;
}

- (void)startErasing {
    if (self.attempted) return;
    self.attempted = YES;
    // Do not bring up a permission dialog for this optional interception.
    if (!CGPreflightPostEventAccess()) return;
    CGEventMask mask = CGEventMaskBit(kCGEventRightMouseDown) |
        CGEventMaskBit(kCGEventRightMouseUp) | CGEventMaskBit(kCGEventRightMouseDragged);
    self.tap = CGEventTapCreate(kCGSessionEventTap, kCGHeadInsertEventTap,
        kCGEventTapOptionDefault, mask, rightClick, (__bridge void *)self);
    if (!self.tap) return;
    CFRunLoopSourceRef source = CFMachPortCreateRunLoopSource(NULL, self.tap, 0);
    CFRunLoopAddSource(CFRunLoopGetMain(), source, kCFRunLoopCommonModes);
    CFRelease(source);
    CGEventTapEnable(self.tap, true);
}

- (void)restoreInput {
    if (!self.restoring) return;
    self.restoring = NO;
    self.canvas.ignoresMouseEvents = !self.drawing;
    self.toolbar.ignoresMouseEvents = NO;
}

- (NSEvent *)receive:(NSEvent *)event {
    if (!event.window || (event.window != self.canvas && event.window != self.toolbar)) return event;
    NSPoint p = [event.window convertPointToScreen:event.locationInWindow];
    NSWindow *bar = self.toolbar;
    if (bar.visible && NSPointInRect(p,bar.frame)) {
        NSRect r = bar.frame;
        CGFloat d = fabs(event.scrollingDeltaY) >= fabs(event.scrollingDeltaX)
            ? event.scrollingDeltaY : -event.scrollingDeltaX;
        if (event.hasPreciseScrollingDeltas) d /= 40.;
        if (self.wheel(self.context,p.x-NSMinX(r),NSMaxY(r)-p.y,d)) return nil;
    }
    // A copied NSEvent keeps the original NSWindow number. Construct
    // a window-independent scroll for WindowServer to hit-test instead.
    // Keep the source tag of smooth-scrolling utilities to avoid applying
    // their acceleration twice.
    static const int64_t forwarded = 0x536879576865656c;
    CGEventRef source = event.CGEvent;
    if (!source) return nil;
    int64_t tag = CGEventGetIntegerValueField(source,kCGEventSourceUserData);
    if (tag == forwarded) return nil;
    // A tagged trackpad event can come back if the target closed or
    // the window server was busy. Never forward the same event twice.
    if (tag) {
        CGEventTimestamp time = CGEventGetTimestamp(source);
        for (size_t i = 0; time && i < 16; ++i) if (_forwarded[i] == time) return nil;
    }
    CGEventRef copy = CGEventCreateScrollWheelEvent(NULL,kCGScrollEventUnitPixel,2,0,0);
    if (!copy) return nil;
    CGEventSetLocation(copy,CGEventGetLocation(source));
    CGEventSetFlags(copy,CGEventGetFlags(source));
    CGEventSetIntegerValueField(copy,kCGEventSourceUserData,tag ?: forwarded);
    static const CGEventField fields[] = {
        kCGScrollWheelEventIsContinuous, kCGScrollWheelEventScrollPhase,
        kCGScrollWheelEventScrollCount, kCGScrollWheelEventMomentumPhase,
        kCGScrollWheelEventDeltaAxis1, kCGScrollWheelEventDeltaAxis2,
        kCGScrollWheelEventFixedPtDeltaAxis1, kCGScrollWheelEventFixedPtDeltaAxis2,
        kCGScrollWheelEventPointDeltaAxis1, kCGScrollWheelEventPointDeltaAxis2,
        kCGScrollWheelEventAcceleratedDeltaAxis1, kCGScrollWheelEventAcceleratedDeltaAxis2,
        kCGScrollWheelEventRawDeltaAxis1, kCGScrollWheelEventRawDeltaAxis2,
        kCGScrollWheelEventMomentumOptionPhase
    };
    for (size_t i = 0; i < sizeof(fields)/sizeof(*fields); ++i) {
        CGEventSetIntegerValueField(copy,fields[i],CGEventGetIntegerValueField(source,fields[i]));
    }
    if (!self.restoring) {
        self.restoring = YES;
        if (self.drawing) self.canvas.ignoresMouseEvents = YES;
        if (bar.visible && NSPointInRect(p,bar.frame)) bar.ignoresMouseEvents = YES;
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW,2*NSEC_PER_MSEC),dispatch_get_main_queue(), ^{
            [self restoreInput];
        });
    }
    if (tag) _forwarded[_next++ % 16] = CGEventGetTimestamp(copy);
    CGEventPost(kCGSessionEventTap,copy);
    CFRelease(copy);
    return nil;
}
@end

void *shunying_input_create(const void *context, InkWheel wheel, InkErase erase) {
    ShunyingInkInput *input = [ShunyingInkInput new];
    input.context = context;
    input.wheel = wheel;
    input.erase = erase;
    __weak ShunyingInkInput *weak = input;
    input.monitor = [NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskScrollWheel
        handler:^NSEvent *(NSEvent *event) {
            ShunyingInkInput *strong = weak;
            return strong ? [strong receive:event] : event;
        }];
    return (__bridge_retained void *)input;
}

bool shunying_input_update(void *handle, bool drawing, bool toolbar, bool erasing) {
    ShunyingInkInput *input = (__bridge ShunyingInkInput *)handle;
    if (!toolbar && input.restoring) [input restoreInput];
    input.drawing = drawing;
    if (!toolbar) input.toolbar = nil;
    if (!input.canvas || (toolbar && !input.toolbar)) {
        for (NSWindow *window in NSApp.windows) {
            if ([window.title isEqualToString:@"Shunying | Ink"]) input.canvas = window;
            if (toolbar && [window.title isEqualToString:@"Shunying | Tools"]) input.toolbar = window;
        }
    }
    if (!drawing && erasing && input.canvas) [input startErasing];
    else if (input.attempted) [input stopErasing];
    return input.tap != NULL;
}

void shunying_input_close(void *handle) {
    ShunyingInkInput *input = (__bridge_transfer ShunyingInkInput *)handle;
    [input restoreInput];
    if (input.monitor) [NSEvent removeMonitor:input.monitor];
    [input stopErasing];
}
