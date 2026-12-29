// SPDX-License-Identifier: Apache-2.0
// Modified for Shunying since the 0.3.9 reference. See docs/lineage.json and NOTICE.txt.
// AppKit tracks an open menu in its own run-loop mode. The regular Carbon
// handler and the application's window loop do not run until tracking ends.
#import <AppKit/AppKit.h>
#import <Carbon/Carbon.h>

typedef bool (*SnapshotCallback)(const void *);

@interface ShunyingMenuCapture : NSObject
@property(nonatomic) const void *context;
@property(nonatomic) EventHotKeyID capture;
@property(nonatomic) SnapshotCallback start;
@property(nonatomic) SnapshotCallback ready;
@property(nonatomic) void (*released)(const void *);
@property(nonatomic,weak) NSMenu *menu;
@property(nonatomic,strong) NSTimer *timer;
@property(nonatomic) BOOL capturing;
@end

@implementation ShunyingMenuCapture
- (void)begin:(NSNotification *)notification {
    if (self.timer) return; // Track the root, even when a submenu opens.
    self.menu = notification.object;
    self.capturing = NO;
    self.timer = [NSTimer timerWithTimeInterval:0.012 target:self selector:@selector(tick:) userInfo:nil repeats:YES];
    [NSRunLoop.mainRunLoop addTimer:self.timer forMode:NSEventTrackingRunLoopMode];
}

- (void)end:(NSNotification *)notification {
    if (notification.object != self.menu) return;
    [self.timer invalidate];
    self.timer = nil;
    self.menu = nil;
    if (self.capturing) {
        self.capturing = NO;
        self.released(self.context);
    }
}

- (void)tick:(NSTimer *)timer {
    if (self.capturing) {
        if (self.ready(self.context)) {
            [timer invalidate];
            [self.menu cancelTrackingWithoutAnimation];
        }
        return;
    }
    // Peek only at registered hotkey events. Leave all other shortcuts
    // and ordinary menu keyboard navigation to their original handlers.
    EventTypeSpec kind = { kEventClassKeyboard, kEventHotKeyPressed };
    EventRef event;
    if (ReceiveNextEvent(1, &kind, kEventDurationNoWait, false, &event) != noErr) return;
    EventHotKeyID key;
    if (GetEventParameter(event, kEventParamDirectObject, typeEventHotKeyID,
                          NULL, sizeof(key), NULL, &key) != noErr ||
        key.signature != self.capture.signature || key.id != self.capture.id) return;
    RetainEvent(event);
    if (RemoveEventFromQueue(GetMainEventQueue(), event) == noErr) {
        self.capturing = self.start(self.context);
        if (!self.capturing) {
            // Defer to the regular handler for permission and error UI.
            [timer invalidate];
            PostEventToQueue(GetMainEventQueue(), event, kEventPriorityHigh);
            [self.menu cancelTrackingWithoutAnimation];
        }
    }
    ReleaseEvent(event);
}
@end

void *shunying_track_menus(const void *context, uint32_t signature, uint32_t key,
                           SnapshotCallback start, SnapshotCallback ready, void (*released)(const void *)) {
    ShunyingMenuCapture *observer = [ShunyingMenuCapture new];
    observer.context = context;
    observer.capture = (EventHotKeyID){ signature, key };
    observer.start = start;
    observer.ready = ready;
    observer.released = released;
    NSNotificationCenter *center = NSNotificationCenter.defaultCenter;
    [center addObserver:observer selector:@selector(begin:) name:NSMenuDidBeginTrackingNotification object:nil];
    [center addObserver:observer selector:@selector(end:) name:NSMenuDidEndTrackingNotification object:nil];
    return (__bridge_retained void *)observer;
}

void shunying_untrack_menus(void *handle) {
    ShunyingMenuCapture *observer = (__bridge_transfer ShunyingMenuCapture *)handle;
    [NSNotificationCenter.defaultCenter removeObserver:observer];
    [observer.timer invalidate];
}